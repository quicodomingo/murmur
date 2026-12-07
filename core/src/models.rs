//! Downloadable models. The transcription model is required (the first-run screens fetch it);
//! punctuation (126 MB) and the language model for the cover (5.2 GB) are optional, downloaded
//! only when the user turns their feature on and deletable from the settings.

use crate::i18n::tr;
use std::fs::{self, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, anyhow};
use serde::{Deserialize, Serialize};

pub struct ModelFile {
    /// Path inside the model's folder.
    pub name: &'static str,
    /// None: not published yet (only usable when copied into the models folder by hand).
    pub url: Option<&'static str>,
    pub bytes: u64,
    /// Checked after every download, so a broken or tampered file is never used.
    pub sha256: &'static str,
}

pub struct OptionalModel {
    pub id: &'static str,
    /// Folder inside the models directory ("" for files shared at its top level).
    pub dir: &'static str,
    pub files: &'static [ModelFile],
    /// Murmur can't transcribe without it: it can't be deleted from the settings.
    pub required: bool,
}

/// Our export of the AINA Conformer for sherpa-onnx (tools/export_conformer_sherpa.py), published
/// with its CC BY 4.0 licence at huggingface.co/quicodomingo/murmur-models.
const CONFORMER_URL_ENCODER: &str = "https://huggingface.co/quicodomingo/murmur-models/resolve/main/conformer-ca-es-sherpa/encoder.onnx";
const CONFORMER_URL_DECODER: &str = "https://huggingface.co/quicodomingo/murmur-models/resolve/main/conformer-ca-es-sherpa/decoder.onnx";
const CONFORMER_URL_JOINER: &str = "https://huggingface.co/quicodomingo/murmur-models/resolve/main/conformer-ca-es-sherpa/joiner.onnx";
const CONFORMER_URL_TOKENS: &str = "https://huggingface.co/quicodomingo/murmur-models/resolve/main/conformer-ca-es-sherpa/tokens.txt";

// Files from other people's repositories are pinned to a commit, and the ones from GitHub releases
// (which can be replaced in place) are copied to ours: a file that changes upstream would fail the
// size and SHA-256 check and leave new installs stuck.

/// Live and final transcription: the AINA Conformer, voice activity and speakers.
pub const TRANSCRIPTION: OptionalModel = OptionalModel {
    id: "transcription",
    dir: "",
    required: true,
    files: &[
        ModelFile { name: "conformer-ca-es-sherpa/encoder.onnx", url: Some(CONFORMER_URL_ENCODER), bytes: 481_422_175, sha256: "bfefe0f94e247475eb5c023a753c1e074b29419f3a441180d9b0b5aeaa5c9590" },
        ModelFile { name: "conformer-ca-es-sherpa/decoder.onnx", url: Some(CONFORMER_URL_DECODER), bytes: 13_787_005, sha256: "cc38a51494333377c3e7b1a7efdf251913a04e93a43d66b8cd12d4858ba78a58" },
        ModelFile { name: "conformer-ca-es-sherpa/joiner.onnx", url: Some(CONFORMER_URL_JOINER), bytes: 3_614_881, sha256: "c168756f6e8a4a5f5677444e8c194e494f697c6a8668133c1d753cb499f445f7" },
        ModelFile { name: "conformer-ca-es-sherpa/tokens.txt", url: Some(CONFORMER_URL_TOKENS), bytes: 1_955, sha256: "0451223f8209d957022aa856857a470731b2dbbcf2ea39e83dee2f298d45682c" },
        ModelFile {
            name: "silero_vad.onnx",
            url: Some("https://huggingface.co/quicodomingo/murmur-models/resolve/main/silero_vad.onnx"),
            bytes: 643_854,
            sha256: "9e2449e1087496d8d4caba907f23e0bd3f78d91fa552479bb9c23ac09cbb1fd6",
        },
        ModelFile {
            name: "nemo_en_titanet_small.onnx",
            url: Some("https://huggingface.co/quicodomingo/murmur-models/resolve/main/nemo_en_titanet_small.onnx"),
            bytes: 40_257_283,
            sha256: "ad4a1802485d8b34c722d2a9d04249662f2ece5d28a7a039063ca22f515a789e",
        },
        ModelFile {
            name: "3dspeaker_eres2net_base.onnx",
            url: Some("https://huggingface.co/quicodomingo/murmur-models/resolve/main/3dspeaker_eres2net_base.onnx"),
            bytes: 39_593_761,
            sha256: "1a331345f04805badbb495c775a6ddffcdd1a732567d5ec8b3d5749e3c7a5e4b",
        },
        ModelFile {
            name: "sherpa-onnx-pyannote-segmentation-3-0/model.onnx",
            url: Some("https://huggingface.co/csukuangfj/sherpa-onnx-pyannote-segmentation-3-0/resolve/9403a6902bb58e3d5ae8c7e77c3422de279db2e0/model.onnx"),
            bytes: 5_992_913,
            sha256: "220ad67ca923bef2fa91f2390c786097bf305bceb5e261d4af67b38e938e1079",
        },
    ],
};

pub const PUNCTUATION: OptionalModel = OptionalModel {
    id: "punctuation",
    dir: "punct-ca",
    required: false,
    // Softcatalà's model (MIT), converted with tools/export_punctuation.py and published at
    // huggingface.co/quicodomingo/murmur-models.
    files: &[
        ModelFile { name: "model.int8.onnx", url: Some("https://huggingface.co/quicodomingo/murmur-models/resolve/main/punct-ca/model.int8.onnx"), bytes: 126_172_226, sha256: "5485384fd69e3d5b7f260c6779bf857c8f82d222e3582f15240bbe5a3a8257ca" },
        ModelFile { name: "tokenizer.json", url: Some("https://huggingface.co/quicodomingo/murmur-models/resolve/main/punct-ca/tokenizer.json"), bytes: 2_296_937, sha256: "e986e7d59bd59b4a712a312548eb7cc450c40696f9f4bc1d88f7bba7cacb7b4b" },
    ],
};

pub const LLM: OptionalModel = OptionalModel {
    id: "llm",
    dir: "llm",
    required: false,
    files: &[ModelFile {
        name: "gemma-4-E4B_q4_0-it.gguf",
        url: Some(
            "https://huggingface.co/google/gemma-4-E4B-it-qat-q4_0-gguf/resolve/4b4a2c1d584be7264f87aac328a1bc739ce81b6c/gemma-4-E4B_q4_0-it.gguf",
        ),
        bytes: 5_154_941_280,
        sha256: "676c35070db6dbe52f93e9c864ee0fba4eddea94b9c875d9cb10daff453fbaee",
    }],
};

/// Live transcription of meetings in English: NVIDIA Parakeet TDT-CTC 110M (CC BY 4.0), its CTC
/// head exported by sherpa-onnx. Writes punctuation and capitals itself.
pub const ENGLISH: OptionalModel = OptionalModel {
    id: "english",
    dir: "parakeet-en",
    required: false,
    files: &[
        ModelFile {
            name: "model.onnx",
            url: Some("https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet_tdt_ctc_110m-en-36000/resolve/3af92f152d32c836acabf38f4c993bc96b80eb2d/model.onnx"),
            bytes: 458_161_021,
            sha256: "936806cf3dd0db5aba53f8c7410bb5632d7a8ad6b2c51009f5e4fc0890ec76bf",
        },
        ModelFile {
            name: "tokens.txt",
            url: Some("https://huggingface.co/csukuangfj/sherpa-onnx-nemo-parakeet_tdt_ctc_110m-en-36000/resolve/3af92f152d32c836acabf38f4c993bc96b80eb2d/tokens.txt"),
            bytes: 9_953,
            sha256: "450e56bd2f036fe5b6aa821865838cc5aa9d8b0106134ce9a9ba0664abe6cd10",
        },
    ],
};

/// Final pass of single-language meetings (Catalan, Spanish or English): OpenAI Whisper
/// large-v3-turbo (MIT) for whisper.cpp, 5-bit (run by the murmur-whisper sidecar).
pub const WHISPER: OptionalModel = OptionalModel {
    id: "whisper",
    dir: "whisper-ggml",
    required: false,
    files: &[ModelFile {
        name: "ggml-large-v3-turbo-q5_0.bin",
        url: Some("https://huggingface.co/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-large-v3-turbo-q5_0.bin"),
        bytes: 574_041_195,
        sha256: "394221709cd5ad1f40c46e6031ca61bce88931e6e088c188294c6d5a55ffa7e2",
    }],
};

/// Final pass of meetings in Catalan: BSC's whisper-3cat-balearic (Apache 2.0, Whisper large-v3
/// fine-tuned on 3CatParla), converted for whisper.cpp and quantized to 5 bits. The best of the
/// ones we measured for every variety of Catalan, Valencian too (bench/dialects.py). Published at
/// huggingface.co/quicodomingo/murmur-models. It writes without punctuation: the punctuation
/// model comes after it.
pub const WHISPER_CA: OptionalModel = OptionalModel {
    id: "whisper-ca",
    dir: "whisper-ggml",
    required: false,
    files: &[ModelFile {
        name: "ggml-3cat-balearic-q5_0.bin",
        url: Some("https://huggingface.co/quicodomingo/murmur-models/resolve/main/whisper-3cat-ggml/ggml-3cat-balearic-q5_0.bin"),
        bytes: 1_081_140_203,
        sha256: "d7821bdd6f827fb643f0ca1584cc1caf8a303bdc657bef73715239d90af8c9c4",
    }],
};

/// Live transcription of meetings in Basque, in beta: HiTZ and Aholab's (UPV/EHU) Basque and
/// Spanish Conformer, Apache 2.0, exported for sherpa-onnx like AINA's and published at
/// huggingface.co/quicodomingo/murmur-models. It writes without punctuation, and Whisper doesn't go
/// over it yet (bench: docs/ROADMAP.md › Euskera).
pub const BASQUE: OptionalModel = OptionalModel {
    id: "basque",
    dir: "conformer-eu-es-sherpa",
    required: false,
    files: &[
        ModelFile { name: "encoder.onnx", url: Some("https://huggingface.co/quicodomingo/murmur-models/resolve/main/conformer-eu-es-sherpa/encoder.onnx"), bytes: 481_422_165, sha256: "43ce870379f7ac1520712145ecdb168336938ce1ed5c0266136fe8fe58e97ecc" },
        ModelFile { name: "decoder.onnx", url: Some("https://huggingface.co/quicodomingo/murmur-models/resolve/main/conformer-eu-es-sherpa/decoder.onnx"), bytes: 13_787_005, sha256: "6df7dfc1d7b0b7d2b50e399cda6373d0567974f0cad1fe3759c04cb9ac38e3e1" },
        ModelFile { name: "joiner.onnx", url: Some("https://huggingface.co/quicodomingo/murmur-models/resolve/main/conformer-eu-es-sherpa/joiner.onnx"), bytes: 3_614_881, sha256: "6caf57bc12cb82d24ce07e6561cfee49c24ef5a50e36fa4467607ae1d762c1e0" },
        ModelFile { name: "tokens.txt", url: Some("https://huggingface.co/quicodomingo/murmur-models/resolve/main/conformer-eu-es-sherpa/tokens.txt"), bytes: 2_150, sha256: "76b685a2c7374f0787b97552cefd6a112fd78eedd6ecd2a6c6163f4b184b2dda" },
    ],
};

/// What the phone needs to transcribe live: AINA's Conformer in int8, voice activity and TitaNet
/// (183 MB). The iPhone has them in the app; Android downloads them the first time it opens,
/// because Google Play caps an app at 200 MB. Not in `ALL`: the computer uses the full ones.
pub const PHONE: OptionalModel = OptionalModel {
    id: "phone",
    dir: "",
    required: true,
    files: &[
        ModelFile { name: "conformer-ca-es-sherpa/encoder.int8.onnx", url: Some("https://huggingface.co/quicodomingo/murmur-models/resolve/main/conformer-ca-es-sherpa/encoder.int8.onnx"), bytes: 137_421_298, sha256: "1ddf969643c7174424709c2e9bfc1d4a57cf11588102ee680164e051f6493f7b" },
        ModelFile { name: "conformer-ca-es-sherpa/decoder.int8.onnx", url: Some("https://huggingface.co/quicodomingo/murmur-models/resolve/main/conformer-ca-es-sherpa/decoder.int8.onnx"), bytes: 3_464_344, sha256: "a6453fc579a36afcc26fea99a31a7a70135bee4e6c7370cbc37af40c9b446b0c" },
        ModelFile { name: "conformer-ca-es-sherpa/joiner.int8.onnx", url: Some("https://huggingface.co/quicodomingo/murmur-models/resolve/main/conformer-ca-es-sherpa/joiner.int8.onnx"), bytes: 913_589, sha256: "ef69fefc38781a2bbcba2c6ef339fa82e555c57639b27864fa29475da94e5250" },
        ModelFile { name: "conformer-ca-es-sherpa/tokens.txt", url: Some(CONFORMER_URL_TOKENS), bytes: 1_955, sha256: "0451223f8209d957022aa856857a470731b2dbbcf2ea39e83dee2f298d45682c" },
        ModelFile { name: "silero_vad.onnx", url: Some("https://huggingface.co/quicodomingo/murmur-models/resolve/main/silero_vad.onnx"), bytes: 643_854, sha256: "9e2449e1087496d8d4caba907f23e0bd3f78d91fa552479bb9c23ac09cbb1fd6" },
        ModelFile { name: "nemo_en_titanet_small.onnx", url: Some("https://huggingface.co/quicodomingo/murmur-models/resolve/main/nemo_en_titanet_small.onnx"), bytes: 40_257_283, sha256: "ad4a1802485d8b34c722d2a9d04249662f2ece5d28a7a039063ca22f515a789e" },
    ],
};

/// The same Basque model in int8 (142 MB instead of 499), for the phone, which downloads it when
/// someone picks Basque (it isn't in the app). Not in `ALL`: the computer uses the full one.
pub const BASQUE_INT8: OptionalModel = OptionalModel {
    id: "basque-int8",
    dir: "conformer-eu-es-sherpa",
    required: false,
    files: &[
        ModelFile { name: "encoder.int8.onnx", url: Some("https://huggingface.co/quicodomingo/murmur-models/resolve/main/conformer-eu-es-sherpa/encoder.int8.onnx"), bytes: 137_421_274, sha256: "28077bfbe5035952f6fcfadee74a3cacb78f67d6e60826a67fb037ab260fb6a4" },
        ModelFile { name: "decoder.int8.onnx", url: Some("https://huggingface.co/quicodomingo/murmur-models/resolve/main/conformer-eu-es-sherpa/decoder.int8.onnx"), bytes: 3_464_343, sha256: "479eecbeadf87eccb63a7d1af8befaeeba30e1142607969e0af106417db8fc69" },
        ModelFile { name: "joiner.int8.onnx", url: Some("https://huggingface.co/quicodomingo/murmur-models/resolve/main/conformer-eu-es-sherpa/joiner.int8.onnx"), bytes: 913_590, sha256: "572b7b4dd753ec2241cdfcef2269db10b8a7cb75cdd0f50826e2f2d4b7e5cdb8" },
        ModelFile { name: "tokens.txt", url: Some("https://huggingface.co/quicodomingo/murmur-models/resolve/main/conformer-eu-es-sherpa/tokens.txt"), bytes: 2_150, sha256: "76b685a2c7374f0787b97552cefd6a112fd78eedd6ecd2a6c6163f4b184b2dda" },
    ],
};

pub const ALL: [&OptionalModel; 7] = [&TRANSCRIPTION, &PUNCTUATION, &LLM, &ENGLISH, &WHISPER, &WHISPER_CA, &BASQUE];

pub fn find(id: &str) -> Result<&'static OptionalModel> {
    ALL.into_iter()
        .find(|m| m.id == id)
        .ok_or_else(|| anyhow!("Model desconegut: {id}"))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub id: &'static str,
    pub installed: bool,
    /// Total size once downloaded.
    pub bytes: u64,
    /// Already on disk (finished files plus a partial download).
    pub downloaded: u64,
    pub downloadable: bool,
    pub required: bool,
}

impl OptionalModel {
    pub fn path(&self, root: &Path) -> PathBuf {
        root.join(self.dir)
    }

    pub fn file(&self, root: &Path, index: usize) -> PathBuf {
        self.path(root).join(self.files[index].name)
    }

    pub fn installed(&self, root: &Path) -> bool {
        (0..self.files.len()).all(|i| self.file(root, i).is_file())
    }

    pub fn status(&self, root: &Path) -> Status {
        let downloaded = (0..self.files.len())
            .map(|i| {
                let path = self.file(root, i);
                fs::metadata(&path)
                    .or_else(|_| fs::metadata(part(&path)))
                    .map(|m| m.len())
                    .unwrap_or(0)
            })
            .sum();
        Status {
            id: self.id,
            installed: self.installed(root),
            bytes: self.files.iter().map(|f| f.bytes).sum(),
            downloaded,
            // Files already on disk don't need a URL.
            downloadable: (0..self.files.len()).all(|i| self.files[i].url.is_some() || self.file(root, i).is_file()),
            required: self.required,
        }
    }

    /// Downloads the missing files, resuming partial ones. `progress(done, total)` is called a
    /// few times per second; setting `cancel` stops it and keeps the partial file for later.
    pub fn download(&self, root: &Path, cancel: &AtomicBool, progress: impl FnMut(u64, u64)) -> Result<()> {
        let mut items = vec![];
        for (i, file) in self.files.iter().enumerate() {
            let target = self.file(root, i);
            let url = match file.url {
                Some(url) => url.to_string(),
                None if target.is_file() => continue,
                None => return Err(anyhow!(tr!("model_not_downloadable"))),
            };
            items.push(Fetch { target, url, bytes: file.bytes, sha256: file.sha256.to_string() });
        }
        fetch_all(&items, cancel, progress)
    }

    /// Installs a newer version from the catalog: the new files are downloaded and checked in a
    /// folder of their own, and only then replace the old ones (a broken download never leaves
    /// Murmur without a model).
    pub fn update(&self, root: &Path, next: &CatalogModel, cancel: &AtomicBool, progress: impl FnMut(u64, u64)) -> Result<()> {
        let staging = root.join(".updates").join(self.id);
        let items: Vec<Fetch> = next
            .files
            .iter()
            .map(|f| {
                if !self.files.iter().any(|known| known.name == f.name) {
                    return Err(anyhow!(tr!("catalog_unknown_file", name = f.name)));
                }
                Ok(Fetch { target: staging.join(&f.name), url: f.url.clone(), bytes: f.bytes, sha256: f.sha256.clone() })
            })
            .collect::<Result<_>>()?;
        fetch_all(&items, cancel, progress)?;
        for f in &next.files {
            let target = self.path(root).join(&f.name);
            if let Some(dir) = target.parent() {
                fs::create_dir_all(dir)?;
            }
            fs::rename(staging.join(&f.name), &target).with_context(|| tr!("install_failed", name = f.name))?;
        }
        let _ = fs::remove_dir_all(&staging);
        set_installed_version(root, self.id, next.version)
    }

    /// Removes the model's files, partial downloads included.
    pub fn delete(&self, root: &Path) -> Result<()> {
        for i in 0..self.files.len() {
            let path = self.file(root, i);
            for p in [part(&path), path] {
                if p.exists() {
                    fs::remove_file(&p)
                        .with_context(|| tr!("delete_failed", path = p.display()))?;
                }
            }
        }
        // Their folders too, if nothing else is left in them.
        for i in 0..self.files.len() {
            if let Some(dir) = self.file(root, i).parent().filter(|d| *d != root) {
                let _ = fs::remove_dir(dir);
            }
        }
        Ok(())
    }
}

/// One file to download: where it goes, from where, its size and its SHA-256.
struct Fetch {
    target: PathBuf,
    url: String,
    bytes: u64,
    sha256: String,
}

/// Downloads every file not already in place, resuming partial ones, after checking there's room
/// for them; each one is verified (size and SHA-256) before taking its final name.
fn fetch_all(items: &[Fetch], cancel: &AtomicBool, mut progress: impl FnMut(u64, u64)) -> Result<()> {
    let total: u64 = items.iter().map(|f| f.bytes).sum();
    let pending: Vec<&Fetch> = items.iter().filter(|f| !f.target.is_file()).collect();
    let missing: u64 = pending
        .iter()
        .map(|f| f.bytes.saturating_sub(fs::metadata(part(&f.target)).map(|m| m.len()).unwrap_or(0)))
        .sum();
    if let Some(first) = pending.first() {
        let dir = first.target.parent().unwrap_or(Path::new("."));
        fs::create_dir_all(dir)?;
        // Room for the files plus a margin, so the Mac isn't left with a full disk.
        let margin = 500_000_000;
        if let Some(free) = free_space(dir) {
            if free < missing + margin {
                return Err(anyhow!(tr!(
                    "disk_space",
                    need = format!("{:.1}", (missing + margin) as f64 / 1e9),
                    free = format!("{:.1}", free as f64 / 1e9),
                )));
            }
        }
    }
    let mut done_before: u64 = items.iter().filter(|f| f.target.is_file()).map(|f| f.bytes).sum();
    for file in pending {
        if let Some(dir) = file.target.parent() {
            fs::create_dir_all(dir)?;
        }
        let partial = part(&file.target);
        let mut have = fs::metadata(&partial).map(|m| m.len()).unwrap_or(0);
        // A partial file that's already whole (the app closed between the last byte and the
        // rename) or too long (the file changed): asking for the rest would get a 416.
        if have >= file.bytes {
            if have == file.bytes && sha256_of(&partial)? == file.sha256 {
                fs::rename(&partial, &file.target)?;
                done_before += file.bytes;
                progress(done_before, total);
                continue;
            }
            let _ = fs::remove_file(&partial);
            have = 0;
        }
        let agent = ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(20))
            .timeout_read(Duration::from_secs(60))
            .build();
        let get = |from: u64| {
            let mut request = agent.get(&file.url);
            if from > 0 {
                request = request.set("Range", &format!("bytes={from}-"));
            }
            request.call()
        };
        let response = match get(have) {
            // The server can't resume from there: start the file over.
            Err(ureq::Error::Status(416, _)) if have > 0 => {
                let _ = fs::remove_file(&partial);
                have = 0;
                get(0)
            }
            r => r,
        }
        .map_err(|e| match e {
            ureq::Error::Status(code, _) => anyhow!(tr!("server_status", code = code)),
            e => anyhow!(tr!("connect_failed", error = e)),
        })?;
        // 206: resumed; 200: the server sends everything again.
        if response.status() != 206 {
            have = 0;
        }
        let mut out = OpenOptions::new()
            .create(true)
            .write(true)
            .append(have > 0)
            .truncate(have == 0)
            .open(&partial)
            .context(tr!("model_write_failed"))?;
        let mut reader = response.into_reader();
        let mut buf = vec![0u8; 1 << 16];
        let mut last = Instant::now();
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Err(anyhow!("cancel·lat"));
            }
            let n = reader.read(&mut buf).context(tr!("download_interrupted"))?;
            if n == 0 {
                break;
            }
            out.write_all(&buf[..n])?;
            have += n as u64;
            if last.elapsed() > Duration::from_millis(250) {
                last = Instant::now();
                progress(done_before + have, total);
            }
        }
        out.flush()?;
        drop(out);
        if have != file.bytes {
            return Err(anyhow!(tr!("download_incomplete", have = have, total = file.bytes)));
        }
        if sha256_of(&partial)? != file.sha256 {
            // Start over next time: resuming a corrupt file would never fix it.
            let _ = fs::remove_file(&partial);
            return Err(anyhow!(tr!("checksum_mismatch")));
        }
        fs::rename(&partial, &file.target)?;
        done_before += file.bytes;
        progress(done_before, total);
    }
    Ok(())
}

fn sha256_of(path: &Path) -> Result<String> {
    use sha2::{Digest, Sha256};
    let mut file = fs::File::open(path)?;
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 20];
    loop {
        let n = file.read(&mut buf)?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hasher.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// Bytes free for this user on the disk holding `dir`.
#[cfg(windows)]
fn free_space(dir: &Path) -> Option<u64> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
    let wide: Vec<u16> = dir.as_os_str().encode_wide().chain(Some(0)).collect();
    let mut free = 0u64;
    // SAFETY: a NUL-terminated path and one out pointer; the totals we don't need are null.
    (unsafe { GetDiskFreeSpaceExW(wide.as_ptr(), &mut free, std::ptr::null_mut(), std::ptr::null_mut()) } != 0).then_some(free)
}

/// Bytes free for this user on the disk holding `dir`.
#[cfg(unix)]
fn free_space(dir: &Path) -> Option<u64> {
    use std::os::unix::ffi::OsStrExt;
    let path = std::ffi::CString::new(dir.as_os_str().as_bytes()).ok()?;
    let mut stat: libc::statvfs = unsafe { std::mem::zeroed() };
    (unsafe { libc::statvfs(path.as_ptr(), &mut stat) } == 0).then(|| stat.f_bavail as u64 * stat.f_frsize as u64)
}

// --- Catalog of model updates ----------------------------------------------------------------

/// What the newest models are: published next to the app's releases. A model update replaces the
/// files of a model with new ones of the same names; anything that needs new code comes with a
/// new version of the app (`minApp`).
pub const CATALOG_URL: &str = "https://raw.githubusercontent.com/quicodomingo/murmur-releases/main/models.json";

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogFile {
    pub name: String,
    pub url: String,
    pub bytes: u64,
    pub sha256: String,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CatalogModel {
    pub version: u32,
    /// Oldest version of Murmur that can use it.
    #[serde(default)]
    pub min_app: Option<String>,
    /// One line on what's better, shown before updating.
    #[serde(default)]
    pub notes: String,
    pub files: Vec<CatalogFile>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Catalog {
    pub models: std::collections::HashMap<String, CatalogModel>,
}

pub fn fetch_catalog() -> Result<Catalog> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(20))
        .build();
    agent
        .get(CATALOG_URL)
        .call()
        .map_err(|e| anyhow!(tr!("catalog_fetch_failed", error = e)))?
        .into_json()
        .context(tr!("catalog_invalid"))
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ModelUpdate {
    pub id: &'static str,
    pub version: u32,
    pub notes: String,
    pub bytes: u64,
}

/// Installed models with a newer version in the catalog that this app can use.
pub fn updates(root: &Path, catalog: &Catalog, app_version: &semver::Version) -> Vec<ModelUpdate> {
    ALL.into_iter()
        .filter(|m| m.installed(root))
        .filter_map(|m| {
            let next = catalog.models.get(m.id)?;
            let usable = next
                .min_app
                .as_deref()
                .and_then(|v| semver::Version::parse(v).ok())
                .is_none_or(|min| app_version >= &min);
            (usable && next.version > installed_version(root, m.id)).then(|| ModelUpdate {
                id: m.id,
                version: next.version,
                notes: next.notes.clone(),
                bytes: next.files.iter().map(|f| f.bytes).sum(),
            })
        })
        .collect()
}

/// `<models>/versions.json`: the version of each installed model (1 = the one built in).
fn versions_path(root: &Path) -> PathBuf {
    root.join("versions.json")
}

pub fn installed_version(root: &Path, id: &str) -> u32 {
    fs::read_to_string(versions_path(root))
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.get(id).and_then(|n| n.as_u64()))
        .map_or(1, |n| n as u32)
}

fn set_installed_version(root: &Path, id: &str, version: u32) -> Result<()> {
    let mut all = fs::read_to_string(versions_path(root))
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .filter(|v| v.is_object())
        .unwrap_or_else(|| serde_json::json!({}));
    all[id] = serde_json::json!(version);
    fs::write(versions_path(root), serde_json::to_string_pretty(&all)?)?;
    Ok(())
}

fn part(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".part");
    path.with_file_name(name)
}

#[cfg(test)]
mod fetch_tests {
    use super::*;

    fn item(dir: &Path, data: &[u8]) -> Fetch {
        use sha2::{Digest, Sha256};
        Fetch {
            target: dir.join("model.bin"),
            // Nothing listens there: any request fails, so a test passes only if none is made.
            url: "http://127.0.0.1:9/model.bin".into(),
            bytes: data.len() as u64,
            sha256: Sha256::digest(data).iter().map(|b| format!("{b:02x}")).collect(),
        }
    }

    #[test]
    fn a_whole_partial_file_is_kept_without_asking_for_more() {
        let dir = std::env::temp_dir().join(format!("murmur-fetch-whole-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let file = item(&dir, b"tot el model");
        fs::write(part(&file.target), b"tot el model").unwrap();
        fetch_all(&[file], &AtomicBool::new(false), |_, _| {}).unwrap();
        assert_eq!(fs::read(dir.join("model.bin")).unwrap(), b"tot el model");
        assert!(!part(&dir.join("model.bin")).exists());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_partial_file_too_long_is_started_over() {
        let dir = std::env::temp_dir().join(format!("murmur-fetch-long-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let file = item(&dir, b"curt");
        let partial = part(&file.target);
        fs::write(&partial, b"massa llarg per ser-ho").unwrap();
        assert!(fetch_all(&[file], &AtomicBool::new(false), |_, _| {}).is_err());
        // Thrown away, so the next try doesn't ask for bytes past the end.
        assert!(fs::metadata(&partial).map(|m| m.len()).unwrap_or(0) == 0);
        let _ = fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod catalog_tests {
    use super::*;

    #[test]
    fn offers_newer_installed_models_this_app_can_use() {
        let root = std::env::temp_dir().join(format!("murmur-catalog-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        // The language model is installed; the others aren't.
        fs::create_dir_all(LLM.path(&root)).unwrap();
        fs::write(LLM.file(&root, 0), b"x").unwrap();
        let catalog: Catalog = serde_json::from_str(
            r#"{"models": {
                "llm": {"version": 2, "minApp": "0.2.0", "notes": "Millor", "files": [{"name": "gemma-4-E4B_q4_0-it.gguf", "url": "https://x", "bytes": 10, "sha256": "ab"}]},
                "transcription": {"version": 5, "files": []}
            }}"#,
        )
        .unwrap();
        let v = |s| semver::Version::parse(s).unwrap();
        let found = updates(&root, &catalog, &v("0.2.0"));
        assert_eq!(found.len(), 1);
        assert_eq!((found[0].id, found[0].version, found[0].bytes), ("llm", 2, 10));
        // Too old an app, or already at that version: nothing.
        assert!(updates(&root, &catalog, &v("0.1.0")).is_empty());
        set_installed_version(&root, "llm", 2).unwrap();
        assert!(updates(&root, &catalog, &v("0.2.0")).is_empty());
        let _ = fs::remove_dir_all(&root);
    }
}
