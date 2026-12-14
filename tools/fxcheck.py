import pathlib,subprocess,struct
root=pathlib.Path('target/release').absolute()
p=subprocess.run([root/'side-b-worker.exe','fx','test',root/'side-b-fx.exe',pathlib.Path('out/gain/release/examples/gain.dll').absolute()],input=struct.pack('<IIIf',48000,1,0,.5)+struct.pack('<f',.4)*2048,capture_output=True,timeout=12)
print(p.returncode,p.stderr[:512],len(p.stdout),p.stdout[:16])
assert p.returncode==0 and p.stdout[:4]==b'SBF1' and len(p.stdout)==8196
x=struct.unpack('<2048f',p.stdout[4:])
print(x[0],x[-1])
assert abs(x[-1]-.2)<.0001
