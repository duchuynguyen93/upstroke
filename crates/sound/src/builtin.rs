//! Recordings compiled into the program: (id, config.json, audio file).

macro_rules! packs {
    ($($id:literal / $audio:literal),* $(,)?) => {
        const PACKS: &[(&str, &str, &[u8])] = &[$((
            $id,
            include_str!(concat!("../packs/", $id, "/config.json")),
            include_bytes!(concat!("../packs/", $id, "/", $audio)),
        )),*];
    };
}

packs! {
    "cherrymx-black-abs" / "sound.ogg",
    "cherrymx-black-pbt" / "sound.ogg",
    "cherrymx-blue-abs" / "sound.ogg",
    "cherrymx-blue-pbt" / "sound.ogg",
    "cherrymx-brown-abs" / "sound.ogg",
    "cherrymx-brown-pbt" / "sound.ogg",
    "cherrymx-red-abs" / "sound.ogg",
    "topre-purple-hybrid-pbt" / "sound.ogg",
    "eg-crystal-purple" / "purple.ogg",
    "eg-oreo" / "oreo.ogg",
}

pub fn get(id: &str) -> Option<(&'static str, &'static [u8])> {
    PACKS
        .iter()
        .find(|(i, _, _)| *i == id)
        .map(|(_, config, audio)| (*config, *audio))
}
