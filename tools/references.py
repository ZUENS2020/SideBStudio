from pathlib import Path
import urllib.request, zipfile, concurrent.futures, hashlib
repos={
"lyswhut/lx-music-desktop":"84b463818107c13933505d937519f3554225f537",
"maotoumao/MusicFreeDesktop":"b50b85edc0ccb8b2e494fcbabc238f09586af982",
"nukeop/nuclear":"b5aea35263b03fe2425c4c31eaa249d03507e908",
"zhongyang219/MusicPlayer2":"22ab2566c74b3dc494d442e6d6a5d32604a52af6"}
def fetch(item):
    repo,sha=item
    path=Path('reference')/(repo.split('/')[-1]+'-'+sha+'.zip')
    path.parent.mkdir(exist_ok=True)
    urllib.request.urlretrieve(f'https://codeload.github.com/{repo}/zip/{sha}',path)
    with zipfile.ZipFile(path) as z:
        assert sha in z.namelist()[0] and not z.testzip()
        print(repo,sha,len(z.namelist()),hashlib.sha256(path.read_bytes()).hexdigest())
with concurrent.futures.ThreadPoolExecutor(4) as pool: list(pool.map(fetch,repos.items()))
