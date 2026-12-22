set -e
python - <<'P'
import json, urllib.request, urllib.parse
from huggingface_hub import snapshot_download
snapshot_download('Zyphra/ZONOS3-Mini', allow_patterns=['gguf/backbone-ptq.gguf','gguf/zac-keep2.gguf','gguf/spk-encoder.gguf','gguf/steer.gguf'], local_dir='mod')
m = json.load(urllib.request.urlopen('https://archive.org/metadata/amor_de_perdicao_1408_librivox', timeout=60))
n = sorted(f['name'] for f in m['files'] if f['name'].endswith('.mp3') and '64kb' not in f['name'])[1]
urllib.request.urlretrieve('https://archive.org/download/amor_de_perdicao_1408_librivox/' + urllib.parse.quote(n), 'amostra.mp3')
P
ffmpeg -v error -y -ss 70 -t 20 -i amostra.mp3 -ac 1 -ar 44100 amostra.wav
