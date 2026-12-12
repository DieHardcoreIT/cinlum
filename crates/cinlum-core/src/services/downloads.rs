use crate::error::{CinlumError, Result};
use crate::models::{DownloadItem, DownloadStatus, MediaItem};
use crate::storage::Storage;
use futures_util::StreamExt;
use reqwest::Client;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, Weak};
use std::time::Duration;
use tokio::io::AsyncWriteExt;
use tokio::sync::{Semaphore, watch};

const MAX_CONCURRENT_DOWNLOADS: usize = 4;
const MAX_QUEUED_DOWNLOADS: usize = 128;

#[derive(Clone, Copy, PartialEq, Eq)]
enum DownloadControl {
    Running,
    Paused,
    Deleted,
}

type ActiveDownloads = Mutex<HashMap<String, watch::Sender<DownloadControl>>>;

struct DownloadRegistration {
    id: String,
    path: Option<String>,
    active: Weak<ActiveDownloads>,
    control: watch::Receiver<DownloadControl>,
}

impl Drop for DownloadRegistration {
    fn drop(&mut self) {
        // The worker has closed its file before this guard is dropped. A delete
        // that raced file creation gets a final cleanup before re-enqueue is allowed.
        if *self.control.borrow() == DownloadControl::Deleted
            && let Some(path) = &self.path
        {
            let _ = std::fs::remove_file(path);
        }
        if let Some(active) = self.active.upgrade() {
            active.lock().unwrap().remove(&self.id);
        }
    }
}

fn persist_download(
    storage: &Storage,
    dl: &DownloadItem,
    control: &watch::Receiver<DownloadControl>,
) {
    // Keep the watch read guard until the write finishes. Deletion obtains the
    // corresponding write guard first, so a late worker cannot recreate its row.
    let state = control.borrow();
    if *state != DownloadControl::Deleted {
        let _ = storage.upsert_download(dl);
    }
}

pub struct DownloadManager {
    http: Client,
    storage: Arc<Storage>,
    active_cancels: Arc<ActiveDownloads>,
    slots: Arc<Semaphore>,
}

impl DownloadManager {
    pub fn new(storage: Arc<Storage>) -> Self {
        Self {
            http: Client::builder()
                .connect_timeout(Duration::from_secs(10))
                .read_timeout(Duration::from_secs(30))
                .build()
                .expect("valid download HTTP client configuration"),
            storage,
            active_cancels: Arc::new(Mutex::new(HashMap::new())),
            slots: Arc::new(Semaphore::new(MAX_CONCURRENT_DOWNLOADS)),
        }
    }

    pub fn enqueue(
        &self,
        item: &MediaItem,
        stream_url: String,
        headers: Vec<(String, String)>,
        download_dir: PathBuf,
        profile_id: String,
    ) -> Result<DownloadItem> {
        let id = format!("{}:{}", item.server_id, item.id);
        std::fs::create_dir_all(&download_dir)?;
        let safe_title: String = item
            .title
            .chars()
            .map(|c| {
                if c.is_alphanumeric() || c == ' ' || c == '-' {
                    c
                } else {
                    '_'
                }
            })
            .collect();
        let file_path = download_dir.join(format!("{}-{}.mkv", safe_title.trim(), item.id));

        let dl = DownloadItem {
            id: id.clone(),
            server_id: item.server_id.clone(),
            item_id: item.id.clone(),
            title: item.title.clone(),
            subtitle: item.subtitle.clone(),
            media_type: item.media_type,
            thumb_url: item.thumb_url.clone(),
            status: DownloadStatus::Queued,
            progress: 0.0,
            downloaded_bytes: 0,
            total_bytes: 0,
            local_path: Some(file_path.to_string_lossy().into_owned()),
            error_message: None,
            profile_id,
        };
        self.spawn_download(dl.clone(), stream_url, headers)?;
        Ok(dl)
    }

    fn spawn_download(
        &self,
        mut dl: DownloadItem,
        stream_url: String,
        headers: Vec<(String, String)>,
    ) -> Result<()> {
        let (tx, mut rx) = watch::channel(DownloadControl::Running);
        {
            let mut active = self.active_cancels.lock().unwrap();
            if active.contains_key(&dl.id) {
                return Err(CinlumError::InvalidInput {
                    message: "This download is already queued or running.".into(),
                });
            }
            if active.len() >= MAX_QUEUED_DOWNLOADS {
                return Err(CinlumError::InvalidInput {
                    message: "The download queue is full. Wait for a download to finish.".into(),
                });
            }
            self.storage.upsert_download(&dl)?;
            active.insert(dl.id.clone(), tx);
        }
        let registration = DownloadRegistration {
            id: dl.id.clone(),
            path: dl.local_path.clone(),
            active: Arc::downgrade(&self.active_cancels),
            control: rx.clone(),
        };

        let http = self.http.clone();
        let storage = self.storage.clone();
        let slots = self.slots.clone();

        tokio::spawn(async move {
            let _registration = registration;
            let _permit = tokio::select! {
                biased;
                _ = rx.changed() => {
                    dl.status = DownloadStatus::Paused;
                    persist_download(&storage, &dl, &rx);
                    return;
                }
                permit = slots.acquire() => permit.expect("download semaphore is not closed"),
            };
            let path = match &dl.local_path {
                Some(p) => PathBuf::from(p),
                None => {
                    dl.status = DownloadStatus::Failed;
                    dl.error_message = Some("Download has no destination path.".into());
                    persist_download(&storage, &dl, &rx);
                    return;
                }
            };

            let existing_len = tokio::fs::metadata(&path)
                .await
                .map(|m| m.len())
                .unwrap_or(0);

            let mut req = http.get(&stream_url);
            for (k, v) in &headers {
                req = req.header(k, v);
            }
            if existing_len > 0 {
                req = req.header("Range", format!("bytes={}-", existing_len));
            }

            dl.status = DownloadStatus::Downloading;
            persist_download(&storage, &dl, &rx);

            let response = tokio::select! {
                biased;
                _ = rx.changed() => {
                    dl.status = DownloadStatus::Paused;
                    persist_download(&storage, &dl, &rx);
                    return;
                }
                response = req.send() => response,
            };
            let resp = match response {
                Ok(r) if r.status().is_success() => r,
                Ok(r) => {
                    dl.status = DownloadStatus::Failed;
                    dl.error_message = Some(format!("HTTP {}", r.status()));
                    persist_download(&storage, &dl, &rx);
                    return;
                }
                Err(e) => {
                    dl.status = DownloadStatus::Failed;
                    dl.error_message = Some(e.without_url().to_string());
                    persist_download(&storage, &dl, &rx);
                    return;
                }
            };

            let content_len = resp.content_length().unwrap_or(0);
            let resumed_bytes = if resp.status() == reqwest::StatusCode::PARTIAL_CONTENT {
                existing_len
            } else {
                0
            };
            let total = resumed_bytes.saturating_add(content_len);
            dl.total_bytes = total as i64;
            dl.downloaded_bytes = resumed_bytes as i64;
            dl.progress = 0.0;

            let file_res = if resp.status() == reqwest::StatusCode::PARTIAL_CONTENT {
                tokio::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&path)
                    .await
            } else {
                tokio::fs::File::create(&path).await
            };

            let mut file = match file_res {
                Ok(f) => f,
                Err(e) => {
                    dl.status = DownloadStatus::Failed;
                    dl.error_message = Some(e.to_string());
                    persist_download(&storage, &dl, &rx);
                    return;
                }
            };

            let mut stream = resp.bytes_stream();
            let mut last_persisted = tokio::time::Instant::now();

            loop {
                let chunk = tokio::select! {
                    biased;
                    _ = rx.changed() => {
                        dl.status = DownloadStatus::Paused;
                        if let Err(error) = file.flush().await {
                            dl.status = DownloadStatus::Failed;
                            dl.error_message = Some(error.to_string());
                        }
                        persist_download(&storage, &dl, &rx);
                        return;
                    }
                    chunk = stream.next() => chunk,
                };
                let Some(chunk_res) = chunk else { break };
                match chunk_res {
                    Ok(chunk) => {
                        if let Err(e) = file.write_all(&chunk).await {
                            dl.status = DownloadStatus::Failed;
                            dl.error_message = Some(e.to_string());
                            persist_download(&storage, &dl, &rx);
                            return;
                        }
                        dl.downloaded_bytes += chunk.len() as i64;
                        if dl.total_bytes > 0 {
                            dl.progress =
                                (dl.downloaded_bytes as f64 / dl.total_bytes as f64).min(1.0);
                        }
                        if last_persisted.elapsed().as_millis() > 500 {
                            persist_download(&storage, &dl, &rx);
                            last_persisted = tokio::time::Instant::now();
                        }
                    }
                    Err(e) => {
                        dl.status = DownloadStatus::Failed;
                        dl.error_message = Some(e.without_url().to_string());
                        persist_download(&storage, &dl, &rx);
                        return;
                    }
                }
            }

            match file.flush().await {
                Ok(()) => {
                    dl.status = DownloadStatus::Completed;
                    dl.progress = 1.0;
                }
                Err(error) => {
                    dl.status = DownloadStatus::Failed;
                    dl.error_message = Some(error.to_string());
                }
            }
            persist_download(&storage, &dl, &rx);
        });
        Ok(())
    }

    pub fn pause(&self, download_id: &str) {
        if let Some(tx) = self.active_cancels.lock().unwrap().get(download_id) {
            tx.send_if_modified(|state| {
                if *state == DownloadControl::Running {
                    *state = DownloadControl::Paused;
                    true
                } else {
                    false
                }
            });
        }
    }

    pub fn cancel_and_delete(&self, download_id: &str) -> Result<()> {
        let active = self.active_cancels.lock().unwrap();
        if let Some(tx) = active.get(download_id) {
            tx.send_replace(DownloadControl::Deleted);
        }
        self.storage.remove_download(download_id)
    }
}

impl Drop for DownloadManager {
    fn drop(&mut self) {
        // Workers only hold a Weak registry reference. Dropping all senders wakes
        // queued, header-waiting and body-waiting workers so they can close files.
        self.active_cancels.lock().unwrap().clear();
    }
}

#[cfg(test)]
mod lifecycle_tests {
    use super::*;
    use crate::models::MediaType;
    use tokio::{io::AsyncReadExt, net::TcpListener, sync::oneshot, task::JoinHandle};

    struct Server {
        url: String,
        ready: Option<oneshot::Receiver<()>>,
        task: JoinHandle<()>,
    }

    impl Drop for Server {
        fn drop(&mut self) {
            self.task.abort();
        }
    }

    impl Server {
        async fn new(response: &'static [u8]) -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let url = format!("http://{}/media", listener.local_addr().unwrap());
            let (ready, receive_ready) = oneshot::channel();
            let task = tokio::spawn(async move {
                let (mut socket, _) = listener.accept().await.unwrap();
                let mut request = [0; 4096];
                let mut used = 0;
                while !request[..used]
                    .windows(4)
                    .any(|window| window == b"\r\n\r\n")
                {
                    let read = socket.read(&mut request[used..]).await.unwrap();
                    assert!(read > 0, "fixture expects a complete bounded HTTP request");
                    used += read;
                }
                if !response.is_empty() {
                    socket.write_all(response).await.unwrap();
                }
                let _ = ready.send(());
                // Deliberately keep both headers and bodies capable of stalling.
                std::future::pending::<()>().await;
            });
            Self {
                url,
                ready: Some(receive_ready),
                task,
            }
        }

        async fn wait_ready(&mut self) {
            tokio::time::timeout(Duration::from_secs(2), self.ready.take().unwrap())
                .await
                .unwrap()
                .unwrap();
        }
    }

    fn setup() -> (tempfile::TempDir, Arc<Storage>, DownloadManager) {
        let dir = tempfile::tempdir().unwrap();
        let storage = Arc::new(Storage::open(dir.path().join("downloads.sqlite3")).unwrap());
        let manager = DownloadManager::new(storage.clone());
        (dir, storage, manager)
    }

    fn item(dir: &std::path::Path, storage: &Storage, id: &str) -> DownloadItem {
        DownloadItem {
            id: id.into(),
            server_id: "server".into(),
            item_id: id.into(),
            title: "Media".into(),
            subtitle: None,
            media_type: MediaType::Movie,
            thumb_url: None,
            status: DownloadStatus::Queued,
            progress: 0.0,
            downloaded_bytes: 0,
            total_bytes: 0,
            local_path: Some(dir.join(format!("{id}.mkv")).to_string_lossy().into_owned()),
            error_message: None,
            profile_id: storage.active_profile().unwrap().id,
        }
    }

    async fn wait_idle(manager: &DownloadManager) {
        tokio::time::timeout(Duration::from_secs(2), async {
            while !manager.active_cancels.lock().unwrap().is_empty() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn pause_cancels_a_request_stalled_before_headers() {
        let (dir, storage, manager) = setup();
        let mut server = Server::new(b"").await;
        let dl = item(dir.path(), &storage, "headers");
        manager
            .spawn_download(dl.clone(), server.url.clone(), vec![])
            .unwrap();
        server.wait_ready().await;
        manager.pause(&dl.id);
        wait_idle(&manager).await;
        assert_eq!(
            storage.list_downloads(&dl.profile_id).unwrap()[0].status,
            DownloadStatus::Paused
        );
        assert_eq!(manager.slots.available_permits(), MAX_CONCURRENT_DOWNLOADS);
    }

    #[tokio::test]
    async fn delete_cancels_stalled_body_without_recreating_record_or_file() {
        let (dir, storage, manager) = setup();
        let mut server = Server::new(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\nx").await;
        let dl = item(dir.path(), &storage, "body");
        manager
            .spawn_download(dl.clone(), server.url.clone(), vec![])
            .unwrap();
        server.wait_ready().await;
        tokio::time::timeout(Duration::from_secs(2), async {
            while !std::path::Path::new(dl.local_path.as_ref().unwrap()).exists() {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
        manager.cancel_and_delete(&dl.id).unwrap();
        wait_idle(&manager).await;
        assert!(storage.list_downloads(&dl.profile_id).unwrap().is_empty());
        assert!(!std::path::Path::new(dl.local_path.as_ref().unwrap()).exists());
    }

    #[tokio::test]
    async fn duplicate_enqueue_does_not_replace_the_active_cancellation_handle() {
        let (dir, storage, manager) = setup();
        let mut server = Server::new(b"").await;
        let dl = item(dir.path(), &storage, "duplicate");
        manager
            .spawn_download(dl.clone(), server.url.clone(), vec![])
            .unwrap();
        server.wait_ready().await;
        assert!(
            manager
                .spawn_download(dl.clone(), server.url.clone(), vec![])
                .is_err()
        );
        manager.pause(&dl.id);
        wait_idle(&manager).await;
        assert_eq!(storage.list_downloads(&dl.profile_id).unwrap().len(), 1);
    }

    #[tokio::test]
    async fn dropping_manager_releases_stalled_workers_and_database() {
        let (dir, storage, manager) = setup();
        let mut server = Server::new(b"").await;
        manager
            .spawn_download(
                item(dir.path(), &storage, "drop"),
                server.url.clone(),
                vec![],
            )
            .unwrap();
        server.wait_ready().await;
        let weak_storage = Arc::downgrade(&storage);
        drop(manager);
        drop(storage);
        tokio::time::timeout(Duration::from_secs(2), async {
            while weak_storage.upgrade().is_some() {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn full_response_to_range_request_resets_byte_count() {
        let (dir, storage, manager) = setup();
        let mut server = Server::new(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\nnew").await;
        let dl = item(dir.path(), &storage, "restart");
        std::fs::write(dl.local_path.as_ref().unwrap(), b"previous-partial").unwrap();
        manager
            .spawn_download(dl.clone(), server.url.clone(), vec![])
            .unwrap();
        server.wait_ready().await;
        wait_idle(&manager).await;
        let stored = storage.list_downloads(&dl.profile_id).unwrap().remove(0);
        assert_eq!(stored.status, DownloadStatus::Completed);
        assert_eq!(stored.downloaded_bytes, 3);
        assert_eq!(stored.total_bytes, 3);
        assert_eq!(
            std::fs::read(dl.local_path.as_ref().unwrap()).unwrap(),
            b"new"
        );
    }

    #[tokio::test]
    async fn queue_is_bounded_and_unstarted_workers_release_on_drop() {
        let (dir, storage, manager) = setup();
        for id in 0..MAX_QUEUED_DOWNLOADS {
            manager
                .spawn_download(
                    item(dir.path(), &storage, &id.to_string()),
                    "http://127.0.0.1:9".into(),
                    vec![],
                )
                .unwrap();
        }
        assert!(
            manager
                .spawn_download(
                    item(dir.path(), &storage, "overflow"),
                    "http://127.0.0.1:9".into(),
                    vec![]
                )
                .is_err()
        );
        let weak_storage = Arc::downgrade(&storage);
        drop(manager);
        drop(storage);
        tokio::time::timeout(Duration::from_secs(2), async {
            while weak_storage.upgrade().is_some() {
                tokio::task::yield_now().await;
            }
        })
        .await
        .unwrap();
    }
}
