# SIDE B Offline SDK 0.1

当前 SDK 是手动调用的本地脚本协议，另有独立的 VST3 试验宿主。

## 脚本
将脚本放在 SideB.exe 同级 scripts 文件夹，文件名为 1 至 40 个小写英文字母、数字或短横线，后缀 .py 或 .js。打开 SYSTEM → SCRIPTS 手动执行。脚本可以读到预览歌曲元数据，仅安装信任的脚本。

脚本从 sideb 变量读取输入。Python 使用裁剪后的 CPython 3.14 纯 Python 标准库并预导入 json，JS 使用本机 C:\Program Files\nodejs\node.exe。未安装该运行时则无法运行 JS。仅支持同步输出一次 JSON。宿主仅接收 message、eq、search，其他字段会使整个回复失败。

```json
{"api":1,"track":{"title":"Demo","artist":"Band","album":"EP","seconds":130},"eq":[0,0,0,0,0,0,0,0,0,0]}
```

没有选中歌曲时 track 为 null。message 必填，search 可选，两者均不超过 256 UTF-8 字节。eq 可选，必须为十个 -12 至 12 的整数，对应 31.25 Hz 至 16 kHz 的倍频程频段。

```js
console.log(JSON.stringify({message:"Only FLAC",search:"ext:flac"}))
```

单次执行通过独立临时 Windows AppContainer，零网络能力、单进程、256 MiB 作业内存限制、3 秒执行时间、脚本 64 KiB、返回 8 KiB。没有授予外部网络的接口。不保证抵御所有恶意本机代码，不要把隔离当作信任依据。

## VST3
在 effects 放入 64 位 Windows 单文件 .vst3，或含 Contents/x86_64-win/同名.vst3 的目录。只复制插件二进制到临时容器。依赖附加资源、登录、驱动或外部 DLL 的插件可能无法使用。选择 SYSTEM → VST3，设置在下次加载歌曲时生效，重启默认关闭。
可在二进制同目录创建同名 .json 参数文件，键是十进制参数 ID，值为 0 到 1 的归一化数值。例如 `{"0":0.5}`。每次处理 512 帧立体声 f32。响应超时后该曲余下部分旁路。初始加载最多等待三秒。当前支持一个实例，未实现原生编辑器、延迟补偿及串联。建议低音量测试。

