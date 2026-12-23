//! The files that the page needs, inside the program.
pub const PAGE: &[u8] = include_bytes!("../assets/web.html");
pub const LOGO: &[u8] = include_bytes!("../assets/logo.png");
pub const ICON: &[u8] = include_bytes!("../assets/favicon.svg");
/// Pictures of amplifiers and pedals.
pub const ARTWORK: &[(&str, &[u8])] = &[
    ("bigmuff", include_bytes!("../assets/artwork/bigmuff.webp")),
    (
        "bluesbreaker",
        include_bytes!("../assets/artwork/bluesbreaker.webp"),
    ),
    ("centaur", include_bytes!("../assets/artwork/centaur.webp")),
    (
        "distortionplus",
        include_bytes!("../assets/artwork/distortionplus.webp"),
    ),
    (
        "fender-bassman-blonde",
        include_bytes!("../assets/artwork/fender-bassman-blonde.webp"),
    ),
    (
        "fender-deluxe-tweed-1957",
        include_bytes!("../assets/artwork/fender-deluxe-tweed-1957.webp"),
    ),
    (
        "fender-pano-verb",
        include_bytes!("../assets/artwork/fender-pano-verb.webp"),
    ),
    (
        "fender-super-reverb-1965",
        include_bytes!("../assets/artwork/fender-super-reverb-1965.webp"),
    ),
    (
        "fender-twin-reverb-silverface",
        include_bytes!("../assets/artwork/fender-twin-reverb-silverface.webp"),
    ),
    (
        "kingsleypage",
        include_bytes!("../assets/artwork/kingsleypage.webp"),
    ),
    (
        "marshall-jtm50-1967",
        include_bytes!("../assets/artwork/marshall-jtm50-1967.webp"),
    ),
    (
        "marshall-super-bass-1968",
        include_bytes!("../assets/artwork/marshall-super-bass-1968.webp"),
    ),
    (
        "morningglory",
        include_bytes!("../assets/artwork/morningglory.webp"),
    ),
    ("octavio", include_bytes!("../assets/artwork/octavio.webp")),
    (
        "orange-gro-100",
        include_bytes!("../assets/artwork/orange-gro-100.webp"),
    ),
    (
        "orange-rockerverb-100-mkii",
        include_bytes!("../assets/artwork/orange-rockerverb-100-mkii.webp"),
    ),
    (
        "ramshead",
        include_bytes!("../assets/artwork/ramshead.webp"),
    ),
    ("rat", include_bytes!("../assets/artwork/rat.webp")),
    (
        "tone-king-imperial-mkii",
        include_bytes!("../assets/artwork/tone-king-imperial-mkii.webp"),
    ),
    ("ts808", include_bytes!("../assets/artwork/ts808.webp")),
    (
        "twinbender",
        include_bytes!("../assets/artwork/twinbender.webp"),
    ),
    (
        "vox-ac30",
        include_bytes!("../assets/artwork/vox-ac30.webp"),
    ),
];
pub const FONT: &[u8] = include_bytes!("../assets/inter.woff2");
/// Cabinets, drawn by `tools/cabs.py`.
pub const CABS: &[(&str, &[u8])] = &[
    (
        "/cab-black-2.webp",
        include_bytes!("../assets/cabs/black-2.webp"),
    ),
    (
        "/cab-black-4.webp",
        include_bytes!("../assets/cabs/black-4.webp"),
    ),
    (
        "/cab-grey-2.webp",
        include_bytes!("../assets/cabs/grey-2.webp"),
    ),
    (
        "/cab-grey-4.webp",
        include_bytes!("../assets/cabs/grey-4.webp"),
    ),
    (
        "/cab-orange-2.webp",
        include_bytes!("../assets/cabs/orange-2.webp"),
    ),
    (
        "/cab-orange-4.webp",
        include_bytes!("../assets/cabs/orange-4.webp"),
    ),
    (
        "/cab-silver-2.webp",
        include_bytes!("../assets/cabs/silver-2.webp"),
    ),
    (
        "/cab-silver-4.webp",
        include_bytes!("../assets/cabs/silver-4.webp"),
    ),
    (
        "/cab-tweed-2.webp",
        include_bytes!("../assets/cabs/tweed-2.webp"),
    ),
    (
        "/cab-tweed-4.webp",
        include_bytes!("../assets/cabs/tweed-4.webp"),
    ),
    (
        "/cab-vox-2.webp",
        include_bytes!("../assets/cabs/vox-2.webp"),
    ),
    (
        "/cab-vox-4.webp",
        include_bytes!("../assets/cabs/vox-4.webp"),
    ),
];
