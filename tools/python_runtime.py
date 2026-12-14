import sys, pathlib, zipfile, shutil
assert sys.version_info[:2]==(3,14)
base=pathlib.Path(sys.base_prefix)
dest=pathlib.Path("target/release/python")
dest.mkdir(exist_ok=True)
for file in ["python.exe","python314.dll","vcruntime140.dll","vcruntime140_1.dll","LICENSE.txt"]:
    shutil.copy2(base/file,dest/file)
with zipfile.ZipFile(dest/"python314.zip","w") as z:
    for f in sorted((base/"Lib").rglob("*.py")):
        p=f.relative_to(base/"Lib")
        if p.parts[0] in {"site-packages","test","idlelib","turtledemo","tkinter","unittest","ensurepip","venv","lib2to3"}:continue
        z.write(f,p.as_posix())
(dest/"python314._pth").write_text('python314.zip\n',encoding="ascii")
