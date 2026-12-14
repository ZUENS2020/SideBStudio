from pathlib import Path
import subprocess, shutil, os, zipfile, hashlib, json, tomllib
out=Path("out")
out.mkdir(exist_ok=True)
dist=Path(os.environ.get("SIDEB_DIST","dist"))
stage=dist/"SideB"
stage.mkdir(parents=True,exist_ok=True)
release=Path("target/release")
registry=Path(os.environ.get("CARGO_HOME",Path.home()/".cargo"))/"registry/src"
files={"SideB.exe":release/"side-b.exe","README.md":Path("README.md"),"side-b-worker.exe":release/"side-b-worker.exe","side-b-fx.exe":release/"side-b-fx.exe"}
for d in ["docs","sdk"]:
    for p in Path(d).rglob("*"):
        if p.is_file():files[p.as_posix()]=p
for d in [Path("sdk/scripts"),release/"python"]:
    for p in d.iterdir():
        if p.is_file():files[d.name+"/"+p.name]=p
with (out/"NOTICE.txt").open("w",encoding="utf-8") as f:
    print("Side B | Cargo lock inventory including optional tools and development dependencies\n",file=f)
    for dep in tomllib.loads(Path("Cargo.lock").read_text(encoding="utf-8"))["package"]:
        name=dep["name"]+"-"+dep["version"]
        source=next(registry.glob("*/"+name),None)
        if not source:continue
        pkg=tomllib.loads((source/"Cargo.toml").read_text(encoding="utf-8"))["package"]
        print("\n---",name,pkg.get("license",""),pkg.get("repository",""),file=f)
        for pattern in ("LICENSE*","COPYING*","NOTICE*","LICENSES/*Royalty*"):
            for path in source.glob(pattern):
                if path.is_file():print(path.read_text(encoding="utf-8",errors="replace"),file=f)
files["NOTICE.txt"]=out/"NOTICE.txt"
entries=[]
for rel,src in files.items():
    p=stage/rel;p.parent.mkdir(exist_ok=True,parents=True);shutil.copy2(src,p)
    if rel not in ["SideB.exe","README.md","NOTICE.txt"]:
        entries.append('('+json.dumps(rel)+',include_bytes!(r"'+str(src.absolute())+'") as &[u8])')
(stage/"effects").mkdir(exist_ok=True)
(stage/"portable.flag").touch()
(out/"payload.rs").write_text("&[\n"+",\n".join(entries)+"\n]",encoding="utf-8")
setup=dist/"SideB-Setup-x64.exe"
subprocess.run(["rustc","--edition=2024","-C","strip=symbols","-O","tools/setup.rs","-o",str(setup)],check=True)
subprocess.run([setup.absolute(),(out/"install-test").absolute()],check=True)
for rel in files: assert (out/"install-test"/rel).read_bytes()==(stage/rel).read_bytes()
archives=[setup]
for name,items in [("Portable",[stage/k for k in files]+[stage/"portable.flag",stage/"effects"]),("SDK",list(Path("sdk").rglob("*")))]:
    path=dist/("SideB-"+name+".zip");archives.append(path)
    with zipfile.ZipFile(path,"w",zipfile.ZIP_DEFLATED,compresslevel=5) as z:
        for p in items:z.write(p,p.relative_to(dist) if name=="Portable" else p)
    with zipfile.ZipFile(path) as z:assert not z.testzip()
if Path(".git").exists():
    archive=dist/"SideB-Source.zip";archives.append(archive)
    subprocess.run(["git","archive","--format=zip","-o",str(archive),"HEAD"],check=True)
with (dist/"SHA256SUMS.txt").open("w") as f:
    for p in archives:print(hashlib.sha256(p.read_bytes()).hexdigest(),p.name,file=f)
print("Validated",len(files),"payload files")
