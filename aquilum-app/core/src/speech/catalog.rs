#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tier {
    Light,
    Accurate,
}

impl Tier {
    pub const ALL: [Tier; 2] = [Tier::Light, Tier::Accurate];

    pub fn key(self) -> &'static str {
        match self {
            Tier::Light => "light",
            Tier::Accurate => "accurate",
        }
    }

    pub fn from_key(key: &str) -> Tier {
        Tier::ALL.into_iter().find(|tier| tier.key() == key).unwrap_or(Tier::Accurate)
    }

    pub fn installed_bytes(self, english: bool) -> u64 {
        let Some(engine) = ENGINE.as_ref() else { return 0 };
        let libraries: u64 = engine.files().iter().map(|library| library.bytes).sum();
        libraries + self.models(english).iter().flat_map(|model| model.files).map(|file| file.bytes).sum::<u64>()
    }

    pub(super) fn models(self, english: bool) -> Vec<&'static Model> {
        let accurate = (self == Tier::Accurate).then_some(&FINAL);
        std::iter::once(draft(english)).chain(accurate).chain(ECHO_NEEDED.then_some(&ECHO)).collect()
    }
}

pub(super) const ECHO_NEEDED: bool = !cfg!(target_os = "android");

pub(super) fn draft(english: bool) -> &'static Model {
    if english { &ENGLISH } else { &DRAFT }
}

pub(super) struct Item {
    pub(super) name: &'static str,
    pub(super) sha256: &'static str,
    pub(super) bytes: u64,
}

pub(super) struct Model {
    pub(super) folder: &'static str,
    source: &'static str,
    pub(super) files: &'static [Item],
}

impl Model {
    pub(super) fn url(&self, item: &Item) -> String {
        format!("{}/{}", self.source, item.name)
    }
}

pub(super) struct Library {
    pub(super) name: &'static str,
    pub(super) bytes: u64,
}

pub(super) struct Archive {
    name: &'static str,
    pub(super) folder: &'static str,
    pub(super) sha256: &'static str,
    pub(super) bytes: u64,
}

impl Archive {
    pub(super) fn url(&self) -> String {
        format!("https://github.com/k2-fsa/sherpa-onnx/releases/download/v2.0.3/{}", self.name)
    }
}

pub(super) struct Engine {
    pub(super) archive: Archive,
    pub(super) runtime: Library,
    pub(super) library: Library,
}

impl Engine {
    pub(super) fn files(&self) -> [&Library; 2] {
        [&self.runtime, &self.library]
    }
}

pub(super) const ENGINE_FOLDER: &str = "engine";

pub(super) const DRAFT: Model = Model {
    folder: "draft",
    source: "https://huggingface.co/csukuangfj/sherpa-onnx-streaming-zipformer-small-ru-vosk-int8-2025-08-16/resolve/31fa603e4f31279c6e1f7600fed13dc4312663ab",
    files: &[
        Item { name: "encoder.int8.onnx", sha256: "e0db705e94ec35d803b1df4f40cda23d064e1142977c80ab288430b109777a9d", bytes: 26_214_060 },
        Item { name: "decoder.onnx", sha256: "89b3088a9e20e1ef7f2e85ce1a3478afe6a9c4ac57369cabcc4beb8e95328ea0", bytes: 2_093_080 },
        Item { name: "joiner.int8.onnx", sha256: "b55784b071ab7512eab4c7c44e4f5478284ef33c83562cc6a249b972515a31e5", bytes: 259_417 },
        Item { name: "tokens.txt", sha256: "93bbbc0bae6b78c0bbb743d4aa9fded3bb5ff3aac5f0200e3a769a5a05e0fdf6", bytes: 6_388 },
    ],
};

pub(super) const ENGLISH: Model = Model {
    folder: "english",
    source: "https://huggingface.co/csukuangfj/sherpa-onnx-streaming-zipformer-en-2023-06-26/resolve/672fbf1b30579d6585301139bb363f42a0ad4a24",
    files: &[
        Item { name: "encoder-epoch-99-avg-1-chunk-16-left-128.int8.onnx", sha256: "563fde436d16cf7607cf408cd6b30909819d03162652ef389c2450ced3f45ac1", bytes: 71_083_163 },
        Item { name: "decoder-epoch-99-avg-1-chunk-16-left-128.int8.onnx", sha256: "98da299f471e38bb4e1a8df579b8cc9122d6039576a77e357b3c60f17dd83b02", bytes: 1_307_236 },
        Item { name: "joiner-epoch-99-avg-1-chunk-16-left-128.int8.onnx", sha256: "d944208d660d67c8d72cd2acaeac971fa5ceb8c80e76c1968148846fedd6e297", bytes: 259_335 },
        Item { name: "tokens.txt", sha256: "49e3c2646595fd907228b3c6787069658f67b17377c60aeb8619c4551b2316fb", bytes: 5_048 },
    ],
};

pub(super) const FINAL: Model = Model {
    folder: "final",
    source: "https://huggingface.co/Dmitriy-yiu/sherpa-onnx-nemo-transducer-punct-giga-am-v4-ru-en-2026-11-28/resolve/c31066d47cb52bca492b1f770c087fe95cdbe913",
    files: &[
        Item { name: "encoder.int8.onnx", sha256: "fb46dc31e87e4984dae9a2505dceb2cb9bf7b45dc12992dd09425dc0a773ce9d", bytes: 240_077_125 },
        Item { name: "decoder.onnx", sha256: "af4b2b18119edd8886f7f1707e425fdf6d33b04fecee10694946c097b75073d2", bytes: 4_600_143 },
        Item { name: "joiner.onnx", sha256: "5dd00da87105cefba92ee239a04d6e1fdb8b22c3e8240223aa435da732828aee", bytes: 2_712_927 },
        Item { name: "tokens.txt", sha256: "4af4f59269ff664ea6a55838b12fa0cb5e07bd5e019202b4d38b3fbc9275e923", bytes: 9_982 },
    ],
};

pub(super) const ECHO: Model = Model {
    folder: "echo",
    source: "https://huggingface.co/Dmitriy-yiu/dtln-aec-128-onnx/resolve/021164b32ef3a21a1b4c09b1004cdbba9c7ccc7d",
    files: &[
        Item { name: "model_128_1.onnx", sha256: "a060e46a6bebed03d6360262d814851dc6c2806cec7c1b6a388e617cae7c082c", bytes: 2_004_506 },
        Item { name: "model_128_2.onnx", sha256: "6b6e312f701a3fad2aac2981ca1ed978d25dffa0bc8da9f33235a2e91f56705a", bytes: 5_285_219 },
    ],
};

#[cfg(all(windows, target_arch = "x86_64"))]
pub(super) const ENGINE: Option<Engine> = Some(Engine {
    archive: Archive { name: "sherpa-onnx-v2.0.3-win-x64-shared-MT-Release-no-tts-lib.tar.bz2", folder: "", sha256: "06bfa330d96cba1963fc7f43df1049db785e0662724a15ff8eb8467d3086db16", bytes: 8_307_815 },
    runtime: Library { name: "onnxruntime.dll", bytes: 17_799_168 },
    library: Library { name: "sherpa-onnx-c-api.dll", bytes: 4_888_064 },
});

#[cfg(all(windows, target_arch = "aarch64"))]
pub(super) const ENGINE: Option<Engine> = Some(Engine {
    archive: Archive { name: "sherpa-onnx-v2.0.3-win-arm64-shared-MT-Release-no-tts-lib.tar.bz2", folder: "", sha256: "a23808658d58808a2e47e8dbc82484b15c8b0833c524fcff9cc44546c1e52f1f", bytes: 7_910_776 },
    runtime: Library { name: "onnxruntime.dll", bytes: 17_635_328 },
    library: Library { name: "sherpa-onnx-c-api.dll", bytes: 5_007_360 },
});

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub(super) const ENGINE: Option<Engine> = Some(Engine {
    archive: Archive { name: "sherpa-onnx-v2.0.3-linux-x64-shared-no-tts-lib.tar.bz2", folder: "", sha256: "7e8dcc277dfab8efdb4a3461df46983fa565a95313732ecb4ae1682f0b3ff58d", bytes: 9_754_798 },
    runtime: Library { name: "libonnxruntime.so", bytes: 27_026_609 },
    library: Library { name: "libsherpa-onnx-c-api.so", bytes: 5_016_320 },
});

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub(super) const ENGINE: Option<Engine> = Some(Engine {
    archive: Archive { name: "sherpa-onnx-v2.0.3-osx-arm64-shared-no-tts-lib.tar.bz2", folder: "", sha256: "fb8854a17d2abd0704217da577a555a6b4b949f509f54f6e5386ded7c74b8818", bytes: 8_763_090 },
    runtime: Library { name: "libonnxruntime.dylib", bytes: 28_775_120 },
    library: Library { name: "libsherpa-onnx-c-api.dylib", bytes: 4_283_664 },
});

#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
pub(super) const ENGINE: Option<Engine> = Some(Engine {
    archive: Archive { name: "sherpa-onnx-v2.0.3-osx-x64-shared-no-tts-lib.tar.bz2", folder: "", sha256: "cd652ba19061af79af4c475681ae2a204e413f529d1e696c1d9517ac23214c07", bytes: 10_005_986 },
    runtime: Library { name: "libonnxruntime.dylib", bytes: 32_315_856 },
    library: Library { name: "libsherpa-onnx-c-api.dylib", bytes: 4_629_056 },
});

#[cfg(all(target_os = "android", target_arch = "aarch64"))]
pub(super) const ENGINE: Option<Engine> = Some(Engine {
    archive: Archive { name: "sherpa-onnx-v2.0.3-android.tar.bz2", folder: "arm64-v8a", sha256: "2a30b222abae6d5cf544df4a1c27944279449c25dbb9c755097189cb45db1df0", bytes: 47_988_767 },
    runtime: Library { name: "libonnxruntime.so", bytes: 22_249_560 },
    library: Library { name: "libsherpa-onnx-c-api.so", bytes: 5_055_368 },
});

#[cfg(all(target_os = "android", target_arch = "x86_64"))]
pub(super) const ENGINE: Option<Engine> = Some(Engine {
    archive: Archive { name: "sherpa-onnx-v2.0.3-android.tar.bz2", folder: "x86_64", sha256: "2a30b222abae6d5cf544df4a1c27944279449c25dbb9c755097189cb45db1df0", bytes: 47_988_767 },
    runtime: Library { name: "libonnxruntime.so", bytes: 25_581_120 },
    library: Library { name: "libsherpa-onnx-c-api.so", bytes: 5_619_648 },
});

#[cfg(not(any(
    all(windows, any(target_arch = "x86_64", target_arch = "aarch64")),
    all(target_os = "linux", target_arch = "x86_64"),
    all(target_os = "macos", any(target_arch = "aarch64", target_arch = "x86_64")),
    all(target_os = "android", any(target_arch = "aarch64", target_arch = "x86_64")),
)))]
pub(super) const ENGINE: Option<Engine> = None;
