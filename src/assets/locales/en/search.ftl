## Search results, field list and saved searches
search-saved-deleted-title = Saved search deleted
search-saved-deleted-text = This saved search was deleted.
search-saved-missing = This saved search no longer exists.
search-saved-name-taken = Another saved search has this name. Choose another name.
search-saved-scope-all = Library and Index
search-saved-scope-library = Library
search-result-origin-index = Index
search-empty-results-title = No results
# The name can be the saved query.
search-saved-title = Saved: { $name }
# The query is the search text.
search-save-accessible = Save the search "{ $query }" in Search
search-saved-delete-accessible = Delete the saved search "{ $name }"
search-saved-editing-title = Editing: { $name }
search-saved-edit-query-accessible = Edit the query of the saved search "{ $name }"
search-saved-rename-accessible = Rename the saved search "{ $name }"
search-saved-duplicate-accessible = Duplicate the saved search "{ $name }"
search-saved-rename-save-accessible = Save the name of the saved search "{ $name }"
search-saved-rename-cancel-accessible = Cancel the rename of the saved search "{ $name }"
search-saved-rename = Rename…
search-saved-name-placeholder = Saved search name
search-saved-status = Saved
search-saved-status-accessible = This search is saved in Search
search-save = Save search
search-delete-button = Delete
search-saved-loading = The app is loading the results of the saved search.
search-saved-edit-query = Edit Query
search-saved-duplicate = Duplicate
search-saved-delete = Delete Saved Search
search-saved-new = New Saved Search
search-saved-new-accessible = New Saved Search. Puts the focus in the search field.
search-saved-query-blank = A saved search needs a query. Type a word, a phrase or a field.
# The database gives the error.
search-saved-query-error = The app could not save the query: { $error }
search-saved-query-save-accessible = Save the query "{ $query }" of this saved search
search-saved-query-cancel-accessible = Cancel the query change, and keep "{ $query }"
search-saved-query-save = Save Query
search-failure-query-rejected-title = Music Index did not accept the query
search-failure-unavailable = Music Index search unavailable
# Music Index search gives the note.
search-index-skip-with-library = { $note } The Library rows show.
search-empty-results-query = No results matched "{ $query }".
search-empty-releases-title = No releases
search-empty-releases-query = No releases matched "{ $query }".
search-empty-tracks-title = No tracks
search-empty-tracks-query = No tracks matched "{ $query }".
search-empty-artists-title = No artists
search-empty-artists-query = No artists matched "{ $query }".
search-empty-backstage-title = No Backstage feeds
search-empty-backstage-query = No Backstage feeds matched "{ $query }".
search-tab-releases = Releases
search-tab-tracks = Tracks
search-tab-artists = Artists
search-tab-backstage = Backstage
# The plus sign marks a minimum count.
search-tab-all-count =
    { $completeness ->
        [partial] { library-list-scope-all } { $count }+
       *[complete] { library-list-scope-all } { $count }
    }
# The plus sign marks a minimum count.
search-tab-releases-count =
    { $completeness ->
        [partial] { search-tab-releases } { $count }+
       *[complete] { search-tab-releases } { $count }
    }
# The plus sign marks a minimum count.
search-tab-tracks-count =
    { $completeness ->
        [partial] { search-tab-tracks } { $count }+
       *[complete] { search-tab-tracks } { $count }
    }
# The plus sign marks a minimum count.
search-tab-artists-count =
    { $completeness ->
        [partial] { search-tab-artists } { $count }+
       *[complete] { search-tab-artists } { $count }
    }
# The plus sign marks a minimum count.
search-tab-backstage-count =
    { $completeness ->
        [partial] { search-tab-backstage } { $count }+
       *[complete] { search-tab-backstage } { $count }
    }
# The plus sign marks a minimum count.
search-tab-all-accessible =
    { $completeness ->
        [partial] Show { library-list-scope-all } search results, { $count }+ found
       *[complete] Show { library-list-scope-all } search results, { $count } found
    }
# The plus sign marks a minimum count.
search-tab-releases-accessible =
    { $completeness ->
        [partial] Show { search-tab-releases } search results, { $count }+ found
       *[complete] Show { search-tab-releases } search results, { $count } found
    }
# The plus sign marks a minimum count.
search-tab-tracks-accessible =
    { $completeness ->
        [partial] Show { search-tab-tracks } search results, { $count }+ found
       *[complete] Show { search-tab-tracks } search results, { $count } found
    }
# The plus sign marks a minimum count.
search-tab-artists-accessible =
    { $completeness ->
        [partial] Show { search-tab-artists } search results, { $count }+ found
       *[complete] Show { search-tab-artists } search results, { $count } found
    }
# The plus sign marks a minimum count.
search-tab-backstage-accessible =
    { $completeness ->
        [partial] Show { search-tab-backstage } search results, { $count }+ found
       *[complete] Show { search-tab-backstage } search results, { $count } found
    }
search-index-detail-source = Source
search-index-detail-id = ID
search-group-feeds = Feeds
search-feed-open-accessible = Open the feed page { $title }
search-feed-row-accessible = Feed: { $title }
search-track-row-accessible = Track: { $title }
search-artist-open-accessible = Open the artist page { $title }
search-release-track-count =
    { $count ->
        [one] { $count } track
       *[other] { $count } tracks
    }
search-release-untitled = Untitled Feed
search-feed-badge = Feed
# The badge gives the roles of the feed.
search-artist-row-badge-accessible = { $row }, { $badge }
search-index-release-kind = release
search-index-track-kind = track
search-index-feed-fallback = Music Index feed
search-index-release-loading = Loading this release from Music Index.
search-index-track-loading = Loading this track from Music Index.
# The service gives the error.
search-index-release-failed = The app could not load this release from Music Index. { $error }
# The service gives the error.
search-index-track-failed = The app could not load this track from Music Index. { $error }
# The values identify the two search runs.
search-index-stop-older-run = The result came from search run { $run }, but a newer search run started. The page shows run { $page }.
# The values identify the two search runs.
search-index-stop-page-run = The result came from search run { $run }, and the page shows run { $page }.
search-index-stop-title = Music Index rows for "{ $query }" did not show
search-examples-title = Example searches
search-saved-menu-accessible = Actions for { $name }
# The example query is inserted as typed.
search-example-accessible = Run the example search { $query }
# The subtitle gives the query or its scope.
search-saved-row-new-accessible = { search-saved-title }, { $subtitle }, { $results }
# The subtitle gives the query or its scope.
search-saved-row-accessible = { search-saved-title }, { $subtitle }
search-examples-hide-accessible = Example searches. Hides the examples.
search-examples-show-accessible = Example searches. Shows the examples.
search-saved-new-count = { $count } new
search-saved-new-results =
    { $count ->
        [one] { $count } new result
       *[other] { $count } new results
    }
search-field-index-scope = Not available with in:index
search-field-library-scope = Not available with a Library-only field or in:library
search-field-loading = Loading names from Music Index
search-field-loading-accessible = Loading artist names from Music Index
search-field-index-error = Names from Music Index did not load
search-field-index-error-note = The Library names show. The next change of the text tries again.
search-field-index-error-accessible = Artist names from Music Index did not load. The Library names show.
search-field-conflict = This query asks for the Library only and for Music Index only. It shows no rows.
search-field-library-only = Library only
search-field-index-error-retry = The next change of the text tries again.
# Music Index search gives the field error.
search-field-error-accessible = Field error, { $error }
search-field-conflict-accessible = Scope conflict, { search-field-conflict }
search-field-list-accessible =
    { $count ->
        [one] Search field list, { $count } row
       *[other] Search field list, { $count } rows
    }
# The token, description and examples come from Music Index search.
search-field-example-available-accessible =
    { $status ->
        [unavailable] Field { $token }, { $description }, placeholder { $example }, for example { $runnable }, { search-field-library-only }, { search-field-index-scope }
        [library] Field { $token }, { $description }, placeholder { $example }, for example { $runnable }, { search-field-library-only }
       *[available] Field { $token }, { $description }, placeholder { $example }, for example { $runnable }
    }
# The token, description and examples come from Music Index search.
search-field-placeholder-accessible =
    { $status ->
        [unavailable] Field { $token }, { $description }, placeholder { $example }, { search-field-library-only }, { search-field-index-scope }
        [library] Field { $token }, { $description }, placeholder { $example }, { search-field-library-only }
       *[available] Field { $token }, { $description }, placeholder { $example }
    }
# The token, description and examples come from Music Index search.
search-field-example-accessible =
    { $status ->
        [unavailable] Field { $token }, { $description }, for example { $example }, { search-field-library-only }, { search-field-index-scope }
        [library] Field { $token }, { $description }, for example { $example }, { search-field-library-only }
       *[available] Field { $token }, { $description }, for example { $example }
    }
# The token, description and examples come from Music Index search.
search-field-accessible =
    { $status ->
        [unavailable] Field { $token }, { $description }, { search-field-library-only }, { search-field-index-scope }
        [library] Field { $token }, { $description }, { search-field-library-only }
       *[available] Field { $token }, { $description }
    }
# Music Index search gives the value, token and description.
search-field-fixed-value-accessible =
    { $status ->
        [index] Value { $value } for { $token }, { $description }, { search-field-index-scope }
        [library] Value { $value } for { $token }, { $description }, { search-field-library-scope }
       *[available] Value { $value } for { $token }, { $description }
    }
# The value is a name from the Library.
search-field-library-value-accessible =
    { $status ->
        [index] Value { $value } for { $token }, from the Library, { search-field-index-scope }
       *[available] Value { $value } for { $token }, from the Library
    }
# The value is a name from Music Index.
search-field-index-value-accessible = Value { $value } for { $token }, from Music Index
search-field-value-source-library = Library
search-field-value-source-index = Music Index
search-failure-query-rejected = Music Index did not accept the query "{ $query }". Change the query, then search again.
search-failure-runtime-summary =
    App could not start the Music Index search because its background runtime is unavailable. No search request was sent.
    Your local library remains available.
    Open Background tools in Settings and choose Check again, then repeat your search.
search-failure-endpoint-summary =
    App could not start the Music Index search because its endpoint configuration or setup is unavailable. No search request was sent.
    Your local library remains available.
    Choose Edit endpoint to open musicindex_endpoint in Settings. Save the correction. Check endpoint validates the saved URL. Run search again sends the original query.
search-failure-tool-summary =
    App could not start the Music Index search because a required tool is unavailable. No search request was sent.
    Your local library remains available.
    Open Background tools in Settings, resolve the reported dependency and check it again before Retry.
search-failure-cancelled-summary =
    App cancelled the Music Index search before it completed.
    Your local library remains available.
    Run the search again when you are ready.
search-failure-request-summary =
    App could not get search results from Music Index.
    Your local library remains available.
    Check your connection and the node address in Settings, then run the search again.
# The time is in UTC. The endpoint and the technical error omit secrets.
search-failure-report-display =
    { "[" }{ $time }] { $summary }
    Resolved index base: { $endpoint }
    { "\u000A" }Technical details
    { $error }
search-failure-details = Details
search-failure-details-open = Details, open
search-failure-details-closed = Details, closed
search-failure-copy-report = Copy report
search-failure-copy-report-accessible = Copy the complete Music Index search failure report
search-playlist-missing-feed-id = Cannot add track without a Music Index feed id
search-playlist-feed-not-indexed = Cannot add track until the feed is indexed locally
search-playlist-feed-no-tracks = Feed has no tracks to add
search-retry-no-index = App did not send the Music Index search again. The search has no Music Index part.
search-retry-open-failed = App could not reopen the original search.
search-retry-complete = App completed the original Index search.
search-retry-superseded = App stopped the original Index search, because a newer search started.
# The counts give the tracks added to the playlist and the tracks downloaded.
search-playlist-add-result =
    { $added ->
        [one] Added { $added } track, downloaded { $downloaded }
       *[other] Added { $added } tracks, downloaded { $downloaded }
    }
search-result-id-invalid = Unexpected search result id format: { $id }
# The ID is from the Library database.
search-track-missing = Track { $id } not found
# The ID is from the Library database.
search-feed-missing = Feed { $id } not found
# The command gives the error.
search-retry-request-failed = App could not complete the original Index search: { $error }
# The operation gives the error.
search-release-navigation-error = Failed to navigate to release: { $error }
# The operation gives the error.
search-track-navigation-error = Failed to navigate to track: { $error }
# The operation gives the error.
search-playlist-feed-error = Error preparing feed: { $error }
# The operation gives the error.
search-results-open-error = Error opening search results: { $error }
search-saved-query-edit-accessible = Edit the query "{ $query }" of this saved search
search-result-loading-accessible = Loading search result
search-result-loading = Loading result
# The database gives the error.
search-saved-read-error = The app could not read the saved searches: { $error }
# The database gives the error.
search-saved-rename-error = The app could not rename the saved search: { $error }
# The database gives the error.
search-saved-duplicate-error = The app could not duplicate the saved search: { $error }
# The database gives the error.
search-saved-count-open-error = The app could not open the database for the saved search counts: { $error }
# The database gives the error.
search-saved-mark-seen-error = The app could not mark the results of the saved search as seen: { $error }
# The database gives the error.
search-save-error = The app could not save the search "{ $query }". Database error: { $error }
# The database gives the error.
search-saved-delete-error = The app could not delete the saved search "{ $query }". Database error: { $error }
# The GUID identifies the feed. The command gives the error.
search-track-feed-read-failed = App could not read the feed { $guid } of this track from Music Index: { $error }
