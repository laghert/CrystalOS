// Wygenerowane przez docs/makieta/budowa/eksport.py, nie edytuj ręcznie.
pub const SIZE: i32 = 384;
pub const FPS: f64 = 30.0;
/// (nazwa, arkusz PNG, liczba klatek, czy grana raz)
pub const ANIMS: [(&str, &[u8], usize, bool); 19] = [
    ("sleep", include_bytes!("../assets/aksel/sleep.png"), 108, false),
    ("wave", include_bytes!("../assets/aksel/wave.png"), 84, false),
    ("idle", include_bytes!("../assets/aksel/idle.png"), 120, false),
    ("listen", include_bytes!("../assets/aksel/listen.png"), 90, false),
    ("sad", include_bytes!("../assets/aksel/sad.png"), 108, false),
    ("badge", include_bytes!("../assets/aksel/badge.png"), 90, true),
    ("cover", include_bytes!("../assets/aksel/cover.png"), 78, true),
    ("peek", include_bytes!("../assets/aksel/peek.png"), 78, false),
    ("weak", include_bytes!("../assets/aksel/weak.png"), 78, false),
    ("strong", include_bytes!("../assets/aksel/strong.png"), 72, true),
    ("measure", include_bytes!("../assets/aksel/measure.png"), 108, false),
    ("lock", include_bytes!("../assets/aksel/lock.png"), 90, false),
    ("serious", include_bytes!("../assets/aksel/serious.png"), 90, true),
    ("think", include_bytes!("../assets/aksel/think.png"), 90, false),
    ("fetch", include_bytes!("../assets/aksel/fetch.png"), 210, false),
    ("wait", include_bytes!("../assets/aksel/wait.png"), 180, false),
    ("tower", include_bytes!("../assets/aksel/tower.png"), 180, false),
    ("error", include_bytes!("../assets/aksel/error.png"), 90, false),
    ("party", include_bytes!("../assets/aksel/party.png"), 72, false),
];
