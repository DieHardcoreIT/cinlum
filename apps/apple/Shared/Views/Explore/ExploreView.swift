import SwiftUI

struct ExploreView: View {
    @EnvironmentObject private var appState: AppState
    @State private var searchQuery = ""
    @State private var searchResults: [CatalogItem] = []
    @State private var selectedForRequest: CatalogItem?

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 24) {
                CinlumSearchBar(
                    placeholder: "Search Seerr & Catalogs...",
                    text: $searchQuery,
                    onSubmit: runCatalogSearch,
                    onClear: { searchResults = [] }
                )
                .padding(.horizontal, CinlumLayout.inset)
                .padding(.top, 20)

                if !searchResults.isEmpty {
                    catalogRowView(title: "Catalog Search Results", items: searchResults)
                }

                if appState.isLoadingExplore && appState.exploreRows.isEmpty {
                    ProgressView("Loading Explore catalogs...")
                        .frame(maxWidth: .infinity, minHeight: 300)
                } else if appState.exploreRows.isEmpty {
                    ContentUnavailableView(
                        "Connect Services to Explore",
                        systemImage: "safari",
                        description: Text("Configure Plex, Trakt, AniList, Simkl, or Seerr in Settings → Services to browse trending titles, watchlists, and submit requests.")
                    )
                    .frame(maxWidth: .infinity, minHeight: 360)
                } else {
                    ForEach(appState.exploreRows, id: \.id) { row in
                        catalogRowView(title: row.title, items: row.items)
                    }
                }
            }
            .padding(.bottom, 40)
            .frame(maxWidth: .infinity, alignment: .leading)
        }
        .frame(maxWidth: .infinity, maxHeight: .infinity)
        .background(CinlumTheme.background(for: appState.settings.themeMode))
        .cinlumPageTitle("Explore & Requests")
        .task { await appState.refreshExplore() }
        .sheet(item: $selectedForRequest) { item in
            SeerrRequestSheet(item: item)
        }
    }

    private func catalogRowView(title: String, items: [CatalogItem]) -> some View {
        VStack(alignment: .leading, spacing: 12) {
            Text(title).cinlumText(.section).padding(.horizontal, CinlumLayout.inset)
            ScrollView(.horizontal, showsIndicators: false) {
                LazyHStack(spacing: CinlumLayout.tv(16, 36)) {
                    ForEach(items, id: \.id) { item in
                        VStack(alignment: .leading, spacing: 6) {
                            ZStack(alignment: .topTrailing) {
                                Group {
                                    if let p = item.posterUrl, let url = URL(string: p) {
                                        AsyncImage(url: url) { img in
                                            img.resizable().aspectRatio(contentMode: .fill)
                                        } placeholder: {
                                            Color(white: 0.14)
                                        }
                                    } else {
                                        Color(white: 0.14)
                                            .overlay(Image(systemName: "film").foregroundStyle(.secondary))
                                    }
                                }
                                .frame(width: CinlumLayout.tv(158, 253), height: CinlumLayout.tv(237, 379))
                                .clipped()
                                .clipShape(RoundedRectangle(cornerRadius: 10, style: .continuous))
                                .overlay(
                                    RoundedRectangle(cornerRadius: 10, style: .continuous)
                                        .strokeBorder(.white.opacity(0.08), lineWidth: 0.75)
                                )

                                if let status = item.seerrStatus {
                                    BadgePill(text: status, tint: status == "Available" ? .green : .indigo)
                                        .padding(6)
                                }
                            }
                            Text(item.title).cinlumText(.poster).lineLimit(1)
                            HStack {
                                if let y = item.year { Text(String(y)).font(.caption).foregroundStyle(.secondary) }
                                Spacer()
                                if item.source == .seerr || item.externalIds.tmdb != nil {
                                    Button("Request") { selectedForRequest = item }
                                        .font(.caption)
                                        .buttonStyle(.bordered)
                                }
                            }
                        }
                        .frame(width: CinlumLayout.tv(158, 253))
                    }
                }
                .padding(.horizontal, CinlumLayout.inset)
            }
        }
    }

    private func runCatalogSearch() {
        guard !searchQuery.trimmingCharacters(in: .whitespaces).isEmpty else { return }
        Task {
            searchResults = (try? await appState.engine.searchCatalog(query: searchQuery)) ?? []
        }
    }
}

struct SeerrRequestSheet: View {
    let item: CatalogItem
    @EnvironmentObject private var appState: AppState
    @Environment(\.dismiss) private var dismiss
    @State private var is4k = false
    @State private var seasonsText = "1"
    @State private var statusMessage: String?

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text("Request on Seerr").font(.title3.bold())
            Text(item.title).font(.headline)
            Toggle("Request in 4K", isOn: $is4k)
            if item.mediaType == .show {
                TextField("Seasons (comma-separated, e.g. 1,2)", text: $seasonsText)
                    .cinlumFieldStyle()
            }
            if let statusMessage {
                Text(statusMessage).font(.caption).foregroundStyle(.green)
            }
            HStack {
                Spacer()
                Button("Cancel") { dismiss() }
                Button("Submit Request") {
                    Task {
                        let tmdbId = Int64(item.externalIds.tmdb ?? item.id) ?? 0
                        let seasons = seasonsText.split(separator: ",").compactMap { Int32($0.trimmingCharacters(in: .whitespaces)) }
                        let payload = SeerrRequestPayload(
                            tmdbId: tmdbId,
                            mediaType: item.mediaType,
                            is4k: is4k,
                            seasons: seasons,
                            serverId: nil,
                            profileId: nil,
                            rootFolder: nil
                        )
                        do {
                            try await appState.engine.requestOnSeerr(payload: payload)
                            statusMessage = "Request submitted!"
                            try? await Task.sleep(nanoseconds: 800_000_000)
                            dismiss()
                        } catch {
                            statusMessage = "Failed: \(error.userFacingMessage)"
                        }
                    }
                }
                .cinlumProminent()
            }
        }
        .padding(22)
        .cinlumSheetSize(width: CinlumLayout.tv(400, 1000))
    }
}
