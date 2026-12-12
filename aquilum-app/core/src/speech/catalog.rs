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

    pub fn installed_bytes(self) -> u64 {
        let Some(engine) = ENGINE.as_ref() else { return 0 };
        let libraries: u64 = engine.files().iter().map(|library| library.bytes).sum();
        libraries + self.models().iter().flat_map(|model| model.files).map(|file| file.bytes).sum::<u64>()
    }

    pub(super) fn models(self) -> Vec<&'static Model> {
        let accurate = (self == Tier::Accurate).then_some(&FINAL);
        [&DRAFT, &VAD].into_iter().chain(accurate).chain(ECHO_NEEDED.then_some(&ECHO)).collect()
    }
}

pub(super) const ECHO_NEEDED: bool = !cfg!(target_os = "android");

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
    pub(super) archive: Option<Archive>,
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
    folder: "tinyasr",
    source: "https://raw.githubusercontent.com/dkaraush/tinyasr/527796edbf93947bc7f6dd1eb170f137e2359180/models",
    files: &[Item { name: "en-ru-uk.tzf.gz", sha256: "5215d4e6c90b9c119f1267862d83833ba5b6ea9c28c5df4ebefe4265e26f2f53", bytes: 33_400_935 }],
};

pub(super) const VAD: Model = Model {
    folder: "vad",
    source: "https://raw.githubusercontent.com/snakers4/silero-vad/57053ec6ef95ab4704d380e3ff5b98c2f093586c/src/silero_vad/data",
    files: &[Item { name: "silero_vad.onnx", sha256: "f6f4407b41e05e277e7f5cfd9b9ae957b1dfe763c6076a934734c0b448e09b31", bytes: 2_204_103 }],
};

pub(super) const FINAL: Model = Model {
    folder: "final",
    source: "https://huggingface.co/Dmitriy-yiu/sherpa-onnx-nemo-transducer-punct-giga-am-v4-ru-en-2026-11-28/resolve/bc272f788404ed858ca7dc7141d609ba66ae4beb",
    files: &[
        Item { name: "encoder.int8.ort", sha256: "be56f1257263e63a20f295d337e2a17c22473a4070b0a231f42addd423659d2b", bytes: 240_478_656 },
        Item { name: "decoder.ort", sha256: "3f2321bf73eb3c928c8eff25653c4f7e56f1444b865e7b76e28447af71251dc3", bytes: 4_605_016 },
        Item { name: "joiner.ort", sha256: "65a8832d08e1841a9273aeb0a5308bdd63cf2bd7142eeeed74046dac8f0b2a99", bytes: 2_719_504 },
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
    archive: Some(Archive { name: "sherpa-onnx-v2.0.3-win-x64-shared-MT-Release-no-tts-lib.tar.bz2", folder: "", sha256: "06bfa330d96cba1963fc7f43df1049db785e0662724a15ff8eb8467d3086db16", bytes: 8_307_815 }),
    runtime: Library { name: "onnxruntime.dll", bytes: 17_799_168 },
    library: Library { name: "sherpa-onnx-c-api.dll", bytes: 4_888_064 },
});

#[cfg(all(windows, target_arch = "aarch64"))]
pub(super) const ENGINE: Option<Engine> = Some(Engine {
    archive: Some(Archive { name: "sherpa-onnx-v2.0.3-win-arm64-shared-MT-Release-no-tts-lib.tar.bz2", folder: "", sha256: "a23808658d58808a2e47e8dbc82484b15c8b0833c524fcff9cc44546c1e52f1f", bytes: 7_910_776 }),
    runtime: Library { name: "onnxruntime.dll", bytes: 17_635_328 },
    library: Library { name: "sherpa-onnx-c-api.dll", bytes: 5_007_360 },
});

#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
pub(super) const ENGINE: Option<Engine> = Some(Engine {
    archive: Some(Archive { name: "sherpa-onnx-v2.0.3-linux-x64-shared-no-tts-lib.tar.bz2", folder: "", sha256: "7e8dcc277dfab8efdb4a3461df46983fa565a95313732ecb4ae1682f0b3ff58d", bytes: 9_754_798 }),
    runtime: Library { name: "libonnxruntime.so", bytes: 27_026_609 },
    library: Library { name: "libsherpa-onnx-c-api.so", bytes: 5_016_320 },
});

#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
pub(super) const ENGINE: Option<Engine> = Some(Engine {
    archive: Some(Archive { name: "sherpa-onnx-v2.0.3-osx-arm64-shared-no-tts-lib.tar.bz2", folder: "", sha256: "fb8854a17d2abd0704217da577a555a6b4b949f509f54f6e5386ded7c74b8818", bytes: 8_763_090 }),
    runtime: Library { name: "libonnxruntime.dylib", bytes: 28_775_120 },
    library: Library { name: "libsherpa-onnx-c-api.dylib", bytes: 4_283_664 },
});

#[cfg(all(target_os = "macos", target_arch = "x86_64"))]
pub(super) const ENGINE: Option<Engine> = Some(Engine {
    archive: Some(Archive { name: "sherpa-onnx-v2.0.3-osx-x64-shared-no-tts-lib.tar.bz2", folder: "", sha256: "cd652ba19061af79af4c475681ae2a204e413f529d1e696c1d9517ac23214c07", bytes: 10_005_986 }),
    runtime: Library { name: "libonnxruntime.dylib", bytes: 32_315_856 },
    library: Library { name: "libsherpa-onnx-c-api.dylib", bytes: 4_629_056 },
});

#[cfg(all(target_os = "android", any(target_arch = "aarch64", target_arch = "x86_64")))]
pub(super) const ENGINE: Option<Engine> = Some(Engine {
    archive: None,
    runtime: Library { name: "libsherpa-onnx-c-api.so", bytes: 0 },
    library: Library { name: "libsherpa-onnx-c-api.so", bytes: 0 },
});

#[cfg(not(any(
    all(windows, any(target_arch = "x86_64", target_arch = "aarch64")),
    all(target_os = "linux", target_arch = "x86_64"),
    all(target_os = "macos", any(target_arch = "aarch64", target_arch = "x86_64")),
    all(target_os = "android", any(target_arch = "aarch64", target_arch = "x86_64")),
)))]
pub(super) const ENGINE: Option<Engine> = None;
