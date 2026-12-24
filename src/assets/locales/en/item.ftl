## Item pages

item-feed-unknown = Unknown Feed
item-identity-open-website-accessible = Open website
item-identity-open-funding-accessible = Open support link
item-identity-copy-nostr-accessible = Copy Nostr identifier
item-identity-open-rss-accessible = Open RSS feed
item-identity-open-index = Open on musicindex.org
item-identity-index-unavailable = Not in the index yet
item-identity-website = Website
item-identity-rss = RSS
item-identity-nostr = Nostr
item-feed-owner = Feed owner
item-metadata-explicit = Explicit
item-metadata-explicit-yes = Yes
item-metadata-duration = Duration
item-metadata-description = Description
item-metadata-artist = Artist
item-named-feed-other = Also named
item-named-feed-conflict = Disagrees on the role
# The sides give the roles from the feed and the release.
item-named-feed-conflict-detail = { $sides } · the link does not count
item-named-feed-role-from-release = Role from the release
item-named-feed-row = { $role }: { $name }
# The targets are ID3 frame identifiers.
item-metadata-resolve-duplicate-target =
    { $count ->
        [one] Resolve duplicate ID3 target: { $targets }
       *[other] Resolve duplicate ID3 targets: { $targets }
    }
# The error comes from the command.
item-metadata-apply-failed = Error applying ID3 edits: { $error }
item-metadata-staged-count =
    { $count ->
        [one] { $count } staged tag edit
       *[other] { $count } staged tag edits
    }
item-metadata-apply-count = Apply tags ({ $count })
item-metadata-duplicate-target = Duplicate target: { $targets }
item-funding-detail = { $name } - { $host }
item-funding-tooltip = Support link: { $detail }
item-funding-accessible = Open support link: { $detail }
# The source identifies the provider of the formatted date.
item-metadata-date-source = { $date } ({ $source })
item-metadata-first-track-date = { $date } (Music Index)
item-metadata-track-count = { $count }
item-artist-page-from-release-accessible = Open the artist page of { $artist }, role from the release
item-artist-page-accessible = Open the artist page of { $artist }
item-artist-name-accessible = Open the artist { $artist }
item-named-feed-open-accessible = Open the page of { $name }
item-contributor-name-role = { $name } ({ $role })
item-contributor-unnamed = Unknown
item-contributor-role-row = - { $role }
item-contributor-role-fallback = Contributor
item-track-list-summary-runtime = { $count } total · { $runtime }
item-track-list-summary = { $count } total
item-track-download = Download
item-track-remove = Remove
item-metadata-reading-embedded = Reading embedded metadata...
item-musicbrainz-searching = Searching MusicBrainz...
item-metadata-reread = Re-read
item-metadata-redownload = Re-download
item-metadata-compare-id3 = Compare ID3
item-metadata-hide-compare = Hide Compare
item-metadata-reading-id3 = Reading ID3...
item-musicbrainz-action = MusicBrainz
item-musicbrainz-hide = Hide MusicBrainz
item-metadata-edit-actions-accessible = Metadata edit actions
item-metadata-applying = Applying tags…
item-metadata-discard-staged = Discard staged
item-identity-copy-nostr = Copy Nostr
item-metadata-release-kind = Release Kind
item-metadata-published = Published
item-metadata-first-track-published = First track published
item-metadata-language = Language
item-metadata-identity = Identity
item-named-feed-role-from-release-note = role from the release
item-release-feed-actions-accessible = Feed release actions
item-release-library-actions-accessible = Library release actions
item-contributors-title = Contributors
item-identity-feed-url = Feed URL
item-identity-guid = GUID
item-contributor-open-website-accessible = Open contributor website
item-contributor-copy-nostr-accessible = Copy contributor Nostr identifier
item-feed-unknown-artist = Unknown
item-release-unknown-album = Unknown Album
item-feed-identity-unnamed-owner = Feed
item-track-credit-role-fallback = Credit
item-track-album-open-accessible = Open the album { $album }
item-feed-website = { $owner } website
item-feed-website-accessible = Open { $owner } website
item-feed-nostr = { $owner } Nostr key
item-feed-nostr-accessible = Copy { $owner } Nostr key
item-track-row-accessible = { $title }, { $duration }
item-track-download-album = Download Album
item-track-download-ep = Download EP
item-track-download-single = Download Single
item-track-download-release = Download Release
item-track-download-album-accessible = Download the album of this track
item-track-download-ep-accessible = Download the EP of this track
item-track-download-single-accessible = Download the single of this track
item-track-download-release-accessible = Download the release of this track
item-copy-feed-result = Copied
item-metadata-release = Release
item-metadata-track-number = Track #
item-metadata-release-date = Release Date
item-metadata-feed-publication-date = Feed publication date
item-metadata-tags = Tags
item-track-download-action = Download Track
item-track-copy-feed = Copy Feed URL
item-track-musicbrainz-lookup = MusicBrainz Lookup
item-inspect-sources = Inspect Sources
item-track-remove-action = Remove Track…
item-track-download-accessible = Download this track
item-track-add-playlist-accessible = Add this track to a playlist
item-track-copy-feed-accessible = Copy the feed URL of this track
item-track-musicbrainz-lookup-accessible = Look up this track in MusicBrainz
item-track-inspect-sources-accessible = Inspect the sources of this track
item-track-remove-accessible = Remove this track from the Library
item-musicbrainz-picker = MusicBrainz: { $selection }
item-musicbrainz-picker-empty = MusicBrainz: No MusicBrainz release
item-track-credits = Credits
item-track-loading = Loading track...
item-track-missing = Track not found
item-musicbrainz-no-recording = No MusicBrainz recording match found
item-playlist-no-choices = No playlists yet
item-playlist-choices-back = Back
item-playlist-create-and-add = Create & Add
item-playlist-create-and-add-track-accessible = Create playlist and add track
item-payment-address-copy = Copy
item-inspect-sources-accessible = Source values of this track

## Track status and payments

item-payment-percentage-missing = —
item-payment-empty = None listed.
# The share is the unformatted payment share. The percent includes the percent sign.
item-payment-segment-fee = { $name } { $percent } (share { $share }, fee)
# The share is the unformatted payment share. The percent includes the percent sign.
item-payment-segment-recipient = { $name } { $percent } (share { $share })
item-payment-bar-fee = { $name } { $percent } (fee)
item-payment-bar-recipient = { $name } { $percent }
item-payment-bar-accessible = Shares: { $recipients }
item-payment-fee-share = { $percent } fee
# The share is the formatted percentage and can identify a fee.
item-payment-row-accessible = { $name }, { $share }
item-payment-copy-address-accessible = Copy the address of { $name }
# The share and total give unformatted payment shares.
item-payment-share-of-total = { $share } of { $total }
item-payment-fee-note-single = The fee to { $name } comes out of the payment, not on top of it.
# The first value can give one name or some names. The last value gives one name.
item-payment-fee-list = { $first } and { $last }
item-payment-fee-note-list = The fees to { $names } come out of the payment, not on top of it.
item-payment-recipients-heading = RECIPIENTS
item-payment-fees-heading = FEES
item-payment-no-recipients = No recipients.
item-payment-no-fees = No fees.
item-payment-unnamed-recipient = Unnamed recipient
item-payment-type-lightning-address = Lightning address
item-payment-type-lightning-node = Lightning node
item-payment-detail-missing = Not stated
item-payment-detail-type = Type
item-payment-detail-shares = Shares
item-payment-detail-custom-key = Custom key
item-payment-detail-custom-value = Custom value
item-track-actions-accessible = Track actions
item-track-more-actions-accessible = More actions for this track
item-track-toggle-description-accessible = Toggle track description
item-copy-feed-busy = Copying…
# Music Index gives the error.
item-copy-feed-read-failed = App could not read the album of this track from Music Index: { $error }
item-copy-feed-no-url = No feed URL
item-copy-feed-failed = Copy failed
item-copy-feed-no-url-detail = Music Index gave no feed URL for the album of this track.
# The error comes from the download command.
item-track-download-error = Download error: { $error }
# The error comes from the removal command.
item-track-remove-error = Remove error: { $error }
item-track-removed = Removed track
item-track-parent-removed = Removed feed

## Release, feed and name pages

item-feed-title-missing = No title
item-feed-release-not-listed = Not listed by this feed
item-feed-other-releases-failed = The app could not load the other releases of this feed from Music Index. The releases in the Library stay on this page.
item-feed-page-failed = The app could not load this feed page from Music Index.
item-feed-page-empty = No feed page is open.
item-feed-title-fact = Title
item-feed-confirmation = Confirmation
item-feed-roles = Roles
item-feed-confirmed-artist-count = Artists that name this feed
item-feed-unconfirmed-artist-count = Artists this feed lists without a link back
item-feed-shared-releases-label-heading = Artists on these releases
item-feed-shared-releases-artist-heading = Labels and other feeds
item-feed-shared-releases-heading = Shares releases with
item-feed-shared-releases-note = The same release names each feed here and this feed. The two feeds of each link confirm it.
item-feed-matched-by-name-note = These releases name no artist feed. The app relates them to this artist by the name only.
item-feed-role-conflict-note = The two feeds give different roles. These links do not count.
item-feed-page-publisher = Publisher
# The GUID identifies the feed.
item-feed-page-loading-library = Loading the Library feed page { $guid }...
# The GUID identifies the feed.
item-feed-page-loading-index = Loading the Index feed page { $guid }...
# The source is the owner of the artist name.
item-feed-album-artist-source = { $name } ({ $source })
# The count includes all release types.
item-feed-shared-release-count =
    { $count ->
        [one] { $count } shared release
       *[other] { $count } shared releases
    }
item-feed-shared-release-count-roles = { item-feed-shared-release-count } · { item-feed-shared-release-roles }
# The roles are the values of the RSS rel attribute.
item-feed-shared-release-roles = releases give rel="{ $roles }"
item-feed-shared-release-no-roles = No stated role
item-feed-derived-artist-count = { $count } — Derived from album credits
item-feed-derived-artist-count-names = { $count } — Derived from album credits ({ $names })
item-feed-open-release-accessible = Open the release { $title }
item-feed-open-playlist-accessible = Open the playlist { $title }
item-feed-open-accessible = Open the feed page of { $title }
item-feed-albums-and-eps-heading = Albums and EPs
item-feed-matched-by-name-heading = Matched by name
item-feed-role-conflict-heading = Links that disagree on the role
item-feed-claims-heading = Claims
# The roles are an English list from musicindex-lib until packet 012.
item-feed-as-roles-heading = As { $roles }
item-name-confirmation = Name only
item-name-about-label = About this page
item-name-about-note = A name is not an identity. These releases state this artist text and name no artist feed.
item-name-library-count-label = In Library
item-name-release-count-label = Releases
item-name-loading = Loading the releases of this name from Music Index.
item-name-load-failed = The app could not load the releases of this name from Music Index. The releases in the Library stay on this page.
item-name-more-releases = Music Index has more releases for this name. This page shows the first 1,000.
item-name-open-artist = Open the artist page
# The artist value is the name that the release states.
item-name-release-credit = names "{ $artist }", no feed
item-name-page-title = Releases that name { $name }
item-name-empty = No release in the Library or in Music Index names { $artist } as its artist and names no artist feed.
item-name-matched-feed = The releases of this name now show on the artist page { $artist }.
item-name-matched-feed-accessible = Open the artist page { $artist }
item-name-release-count = { $count }
# The feed value is its title. The roles are the values that each side gives.
item-feed-roles-album-first = The album: { $albumRoles } · { $feed }: { $feedRoles }
# The feed value is its title. The roles are the values that each side gives.
item-feed-roles-feed-first = { $feed }: { $feedRoles } · the album: { $albumRoles }
item-feed-role-unstated = no role
item-release-track-remove = Remove…
item-release-track-remove-playlist = Remove from Playlist
item-release-track-menu-back-accessible = Back to track actions
item-release-track-removing = Removing
item-release-track-musicbrainz-pending = MusicBrainz: pending
item-release-track-musicbrainz-working = MusicBrainz: looking up
item-release-track-musicbrainz-complete = MusicBrainz: no missing fields
item-release-track-musicbrainz-done = MusicBrainz: done
item-release-track-musicbrainz-skipped = MusicBrainz: skipped
item-podroll-heading = Recommended music
item-public-playlist-copy = Copy to My Playlists…
item-public-playlist-copy-accessible = Copy the public playlist { $title } to My Playlists
item-release-track-add-playlist-accessible = Add { $title } to a playlist
item-release-track-download-accessible = Download { $title }
item-release-track-inspect-accessible = Inspect the sources of { $title }
item-playlist-track-move-up-accessible = Move { $title } up
item-playlist-track-move-down-accessible = Move { $title } down
item-playlist-track-remove-accessible = Remove { $title } from this playlist
item-release-track-remove-accessible = Remove { $title } from the Library…
item-album-menu-accessible = More actions for this album
item-album-add-playlist-accessible = Add this album to a playlist
item-album-copy-feed-accessible = Copy the feed URL of this album
item-album-musicbrainz-accessible = Look up missing MusicBrainz fields for this album
item-release-remove-album = Remove Album…
item-release-download-accessible-album = Download this album
item-release-remove-accessible-album = Remove this album from the Library
item-release-remove-ep = Remove EP…
item-release-download-accessible-ep = Download this EP
item-release-remove-accessible-ep = Remove this EP from the Library
item-release-remove-single = Remove Single…
item-release-download-accessible-single = Download this single
item-release-remove-accessible-single = Remove this single from the Library
item-album-actions-accessible = Album actions
item-playlist-create-and-add-album-accessible = Create playlist and add album
item-feed-toggle-description-accessible = Toggle feed description
item-list-select-singles-accessible = Select singles
item-list-done-singles-accessible = Done selecting singles
item-badge-release = Release
item-badge-recording = Recording
item-badge-live = Live
item-badge-person = Person
item-badge-role = Role
item-badge-generic = Item
item-badge-diff-match = matches
item-badge-diff-different = different
item-badge-diff-missing = missing
item-feed-content-frame-missing = ContentList frame not found
# The error comes from the app.
item-feed-open-failed = The app could not open the feed page: { $error }
# The error comes from the image store.
item-feed-image-store-failed = The app could not store the image of the artist feed: { $error }
item-recent-music-unavailable = Recent music unavailable
item-release-download-no-tracks = the release has no tracks.
item-track-download-no-longer-stored = the track is no longer stored.
item-playlist-create-and-add-selection-accessible = Create playlist and add the selection
item-playlist-rss-check-unavailable = The background runtime is not available.
# The error comes from the app.
item-playlist-database-open-failed = App could not open the playlist database: { $error }
# The error comes from the app.
item-track-download-read-failed = the app could not read the track from the database. { $error }
