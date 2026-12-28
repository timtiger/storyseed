"""Prepare optional offline Mandarin TTS assets. Never called on MCP startup."""
import argparse
import hashlib
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tarfile
import tempfile
from urllib.request import urlopen
import venv

KOKORO = "kokoro-int8-multi-lang-v1_1"
KOKORO_URL = f"https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/{KOKORO}.tar.bz2"
KOKORO_SHA = "6ea79a9e7384721688b715d0fd4075a057559ca98e82b17760ead993918c777c"
QWEN_URL = "https://modelscope.cn/models/Qwen/Qwen3-TTS-12Hz-0.6B-CustomVoice/resolve/master/"
QWEN = {
    "config.json": "81aca2b6fac304944d8acf345272d8a9a727d5fc2e2e66b222ab4729340c7455",
    "configuration.json": "c502b6328c67638b401df8dd05de89e9e8d1cff9cd0ada10dfbdbe13556c20de",
    "generation_config.json": "f1b90b4513f3b34c62851049e2492d7b4c5940daf1276f89c82b8ef04127f3aa",
    "merges.txt": "599bab54075088774b1733fde865d5bd747cbcc7a547c5bc12610e874e26f5e3",
    "model.safetensors": "bc3c7e785eb961179c25450d1acff03f839e0002f2f3a5aeb67b5735c0fa2adb",
    "preprocessor_config.json": "efdde1022ea9d76928bf7a9cd53139138f5ba2e466e837f08f6105ab1af1c119",
    "speech_tokenizer/config.json": "ee65bb901c876664ab8707c487157aa1a6ee57c65969b28fb5ec9dc211e68167",
    "speech_tokenizer/configuration.json": "6bc26d64eb5024b4d1dab5a52371958b429256d6c9d59787f1f5294a54e0cebd",
    "speech_tokenizer/model.safetensors": "836b7b357f5ea43e889936a3709af68dfe3751881acefe4ecf0dbd30ba571258",
    "speech_tokenizer/preprocessor_config.json": "fcb3805e597e786d4067706e602f6688524640f8d3396790e2e09b5942fcbdfb",
    "tokenizer_config.json": "dc3c31c3bdaedd5016382bb3cbe07323026775ad51f5a4fb564505992ae4a670",
    "vocab.json": "ca10d7e9fb3ed18575dd1e277a2579c16d108e32f27439684afa0e10b1440910"
}


QWEN17 = dict(QWEN, **{
    "config.json": "17a07f527a1c25ea30b4e023a184482a23d3e279d697b1dc81b1bde498d29cf9",
    "model.safetensors": "38b1d5971bdbd982b561cccec982669a53b0537c3cf5e9bd4778ed07bb2f5137",
})


def fetch(url, target, digest, local=None):
    target.parent.mkdir(exist_ok=True, parents=True)
    if target.exists():
        with target.open("rb") as src:
            if hashlib.file_digest(src, "sha256").hexdigest() != digest:
                raise ValueError(f"Unexpected checksum, preserved existing {target}")
        return
    print("Downloading", target.name, flush=True)
    with tempfile.TemporaryDirectory(dir=target.parent) as temp:
        staging = Path(temp)/"download"
        if local and local.is_file():
            with local.open("rb") as src:
                if hashlib.file_digest(src, "sha256").hexdigest() == digest:
                    shutil.copyfile(local, staging)
        if not staging.exists():
            with urlopen(url, timeout=120) as response, staging.open("xb") as dst:
                shutil.copyfileobj(response, dst, length=1024*1024)
        with staging.open("rb") as src:
            if hashlib.file_digest(src, "sha256").hexdigest() != digest:
                raise ValueError(f"Download failed verification for {target.name}")
        os.link(staging, target)


def prepare(home, engine):
    if sys.version_info < (3, 12):
        raise SystemExit("Use Python 3.12 or newer with pip for local voices.")
    home.mkdir(exist_ok=True, parents=True)
    python = home/"env"/("Scripts/python.exe" if os.name == "nt" else "bin/python")
    if not python.exists():
        venv.create(home/"env", with_pip=True)
    packages = ["numpy", "sherpa-onnx==2.0.4"] if engine == "kokoro" else ["qwen-tts==0.1.1"]
    subprocess.run([sys.executable, "-m", "pip", "--python", str(python), "install", *packages], check=True)
    if engine in ("qwen", "qwen17"):
        large = engine == "qwen17"
        url = QWEN_URL.replace("0.6B", "1.7B") if large else QWEN_URL
        other = home/("qwen" if large else "qwen17")
        for name, digest in (QWEN17 if large else QWEN).items():
            shared = other/name if QWEN[name] == QWEN17[name] else None
            fetch(url+name, home/engine/name, digest, shared)
    elif not (home/KOKORO).exists():
        archive = home/"k.tar.bz2"
        fetch(KOKORO_URL, archive, KOKORO_SHA)
        with tempfile.TemporaryDirectory(dir=home) as temp:
            with tarfile.open(archive) as model:
                model.extractall(temp, filter="data")
            (Path(temp)/KOKORO).rename(home/KOKORO)
    else:
        for name in ("model.int8.onnx", "tokens.txt", "voices.bin", "lexicon-zh.txt", "lexicon-us-en.txt",
                     "phone-zh.fst", "date-zh.fst", "number-zh.fst"):
            if not (home/KOKORO/name).is_file():
                raise ValueError(f"Missing {name} in {home/KOKORO}, try a new model folder")
    print(f"STORYSEED_TTS_PYTHON={python}\nSTORYSEED_VOICE_HOME={home}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("engine", choices=("kokoro","qwen","qwen17"))
    parser.add_argument("--home", type=Path, default=Path.home()/".storyseed"/"voices")
    args = parser.parse_args()
    prepare(args.home.resolve(), args.engine)
