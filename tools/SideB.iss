; Side B · Windows x64 · per-user, one stable identity across upgrades
#define Site "https://github.com/ZUENS2020/SideBStudio"
[Setup]
AppId=SideB
AppName=Side B
AppVersion={#Version}
AppPublisher=ZUENS2020
AppPublisherURL={#Site}
AppSupportURL={#Site}/issues
AppUpdatesURL={#Site}/releases/latest
VersionInfoVersion={#Version}.0
VersionInfoDescription=Side B Installer
SetupArchitecture=x64
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
PrivilegesRequired=lowest
DefaultDirName={localappdata}\Programs\SideB
UsePreviousAppDir=not PortableUpdate
Uninstallable=not PortableUpdate
UsePreviousTasks=not PortableUpdate
DisableDirPage=auto
DisableProgramGroupPage=yes
DisableWelcomePage=no
DisableReadyPage=no
WizardStyle=modern dynamic
WizardImageFile={#Art}\wizard.png
WizardSmallImageFile={#Art}\small.png
SetupIconFile={#Art}\SideB.ico
UninstallDisplayIcon={app}\SideB.exe
UninstallDisplayName=Side B
OutputBaseFilename=SideB-Setup-x64
CloseApplications=no
RestartApplications=no
SetupLogging=yes
UninstallLogging=yes
Compression=lzma2/fast
SolidCompression=yes
ShowLanguageDialog=no

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "zh"; MessagesFile: "compiler:Languages\ChineseSimplified.isl"

[Messages]
zh.WelcomeLabel1=欢迎安装 Side B
zh.WelcomeLabel2=版本 {#Version}  ·  Windows x64%n%n只为当前用户安装，无需管理员权限。已有的曲库、歌单和设置会保留。%n%n全新安装后，首次启动会从 GitHub 后台下载歌词、翻译和脚本插件。本地音乐可离线播放。
zh.FinishedHeadingLabel=Side B 已就绪
zh.FinishedLabel=打开 Side B，选择音乐文件夹，开始播放。%n%n插件可以在「设置 → 插件」中管理。在线歌词查询需要单独授权。
zh.ConfirmUninstall=确定卸载 %1 吗？%n%n将移除程序及快捷方式。音乐文件、资料库、歌词缓存、插件和设置会保留。
en.WelcomeLabel1=Welcome to Side B
en.WelcomeLabel2=Version {#Version}  ·  Windows x64%n%nInstall for this account without administrator rights. Existing libraries, playlists and preferences are preserved.%n%nOn first launch, Side B downloads essential plugins from GitHub in the background. Local playback works offline.
en.FinishedHeadingLabel=Side B is ready
en.FinishedLabel=Open Side B and choose a music folder. Manage plugins in Settings. Online lyrics require separate permission.
en.ConfirmUninstall=Uninstall %1 and remove its shortcuts? Music, library, cached lyrics, plugins and preferences will be kept.

[CustomMessages]
zh.Busy=Side B 正在运行。请右键单击系统托盘中的 Side B 图标并选择「退出」，然后重试。
en.Busy=Side B is running. Exit Side B from the notification area and try again.
zh.Unsafe=请选择一个空文件夹。请勿覆盖便携版或用户资料目录。
en.Unsafe=Choose an empty folder. Do not overwrite a portable installation or profile.
zh.Older=本机已安装更新的 Side B，请使用最新安装包。
en.Older=A newer version of Side B is installed. Use the latest installer.
zh.Launch=打开 Side B
en.Launch=Launch Side B

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked; Check: not PortableUpdate

[Files]
#include "payload.iss"

[Icons]
Name: "{userprograms}\Side B"; Filename: "{app}\SideB.exe"; WorkingDir: "{app}"; Check: not PortableUpdate
Name: "{userdesktop}\Side B"; Filename: "{app}\SideB.exe"; WorkingDir: "{app}"; Tasks: desktopicon; Check: not PortableUpdate

[Run]
Filename: "{app}\SideB.exe"; Parameters: "{code:ResumeArgs}"; WorkingDir: "{app}"; Flags: nowait; Check: RestartPlayer
Filename: "{app}\SideB.exe"; Description: "{cm:Launch}"; WorkingDir: "{app}"; Flags: postinstall nowait skipifsilent

[Code]
const
  UninstallKey = 'Software\Microsoft\Windows\CurrentVersion\Uninstall\SideB_is1';

var
  InstallGate: TFileStream;

function Updating: Boolean;
begin
  Result := WizardSilent and (ExpandConstant('{param:SIDEBUPDATE|0}') = '1');
end;

function PortableUpdate: Boolean;
begin
  Result := Updating and (ExpandConstant('{param:SIDEBPORTABLE|0}') = '1');
end;

function RestartPlayer: Boolean;
begin
  Result := Updating and (ExpandConstant('{param:SIDEBRESTART|0}') = '1');
end;

function ResumeArgs(Param: String): String;
begin
  Result := '--after-update';
  if ExpandConstant('{param:SIDEBRESUME|0}') = '1' then
    Result := Result + ' --resume-after-update';
end;

function Busy: Boolean;
var
  Stream: TFileStream;
  Lock: String;
begin
  Result := False;
  Lock := ExpandConstant('{localappdata}\SideB\instance.lock');
  if not IsUninstaller then begin
    if PortableUpdate then Lock := ExpandConstant('{app}\Data\instance.lock');
  end;
  if (Lock = ExpandConstant('{localappdata}\SideB\instance.lock')) and
     not DirExists(ExtractFileDir(Lock)) and FileExists(ExpandConstant('{localappdata}\SideBStudio\library.sqlite')) then
    Lock := ExpandConstant('{localappdata}\SideBStudio\instance.lock');
  if GetEnv('SIDEB_HOME') <> '' then Lock := AddBackslash(GetEnv('SIDEB_HOME')) + 'instance.lock';
  if not FileExists(Lock) then exit;
  try
    Stream := TFileStream.Create(Lock, fmOpenRead or fmShareExclusive);
    Stream.Free;
  except
    Result := True;
  end;
end;

function PreviousDir: String;
begin
  Result := RemoveBackslashUnlessRoot(ExpandConstant('{localappdata}\Programs\SideB'));
  if not FileExists(Result + '\SideB.exe') then Result := '';
end;

function ShouldSkipPage(PageID: Integer): Boolean;
begin
  Result := (PageID = wpSelectDir) and (PreviousDir <> '');
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Dir, Registered, Old: String;
  V, NewV: Int64;
  Entry: TFindRec;
  Wait: Integer;
begin
  Result := '';
  Dir := RemoveBackslashUnlessRoot(ExpandConstant('{app}'));
  if Updating then begin
    Wait := 0;
    while Busy and (Wait < 100) do begin
      Sleep(100);
      Wait := Wait + 1;
    end;
    if Busy then begin
      Result := CustomMessage('Busy');
      exit;
    end;
    if not FileExists(Dir + '\SideB.exe') or not FileExists(Dir + '\sideb.catalog.json') then begin
      Result := CustomMessage('Unsafe');
      exit;
    end;
    if PortableUpdate then begin
      if not FileExists(Dir + '\portable.flag') then Result := CustomMessage('Unsafe')
      else if GetVersionNumbersString(Dir + '\SideB.exe', Old) then begin
        if not StrToVersion(Old, V) or not StrToVersion('{#Version}', NewV) or
           (ComparePackedVersion(V, NewV) > 0) then Result := CustomMessage('Older');
      end else if CompareText(GetSHA256OfFile(Dir + '\SideB.exe'),
          '205f4b79bfaaf766d8f8ddf490595cb75bbf990646fe21709c186d518d920cc9') <> 0 then
        Result := CustomMessage('Unsafe');
      exit;
    end;
  end;
  Registered := '';
  if RegQueryStringValue(HKCU, UninstallKey, 'InstallLocation', Registered) then
    Registered := RemoveBackslashUnlessRoot(Registered);
  if Registered = '' then Registered := PreviousDir;
  if RegQueryStringValue(HKCU, UninstallKey, 'DisplayVersion', Old) and
     StrToVersion(Old, V) and StrToVersion('{#Version}', NewV) and
     (ComparePackedVersion(V, NewV) > 0) then begin
    Result := CustomMessage('Older');
    exit;
  end;
  if Busy then begin
    Result := CustomMessage('Busy');
    exit;
  end;
  if (FileExists(Dir + '\portable.flag')) or
     ((Registered <> '') and (CompareText(Dir, Registered) <> 0)) or
     (CompareText(Dir, ExpandConstant('{localappdata}\SideB')) = 0) then begin
    Result := CustomMessage('Unsafe');
    exit;
  end;
  if (Registered = '') and FindFirst(Dir + '\*', Entry) then begin
    try
      repeat
        if (Entry.Name <> '.') and (Entry.Name <> '..') then begin
          Result := CustomMessage('Unsafe');
          exit;
        end;
      until not FindNext(Entry);
    finally
      FindClose(Entry);
    end;
  end;
end;

procedure CurStepChanged(Step: TSetupStep);
var
  Path: String;
begin
  Path := ExpandConstant('{app}\.sideb-install.lock');
  if Step = ssInstall then begin
    ForceDirectories(ExtractFileDir(Path));
    InstallGate := TFileStream.Create(Path, fmCreate);
    if Busy then RaiseException(CustomMessage('Busy'));
  end;
  if (Step = ssPostInstall) and (InstallGate <> nil) then begin
    InstallGate.Free;
    InstallGate := nil;
    DeleteFile(Path);
  end;
end;

procedure DeinitializeSetup;
begin
  if InstallGate <> nil then InstallGate.Free;
end;

function InitializeUninstall(): Boolean;
begin
  Result := not Busy;
  if not Result then
    SuppressibleMsgBox(CustomMessage('Busy'), mbError, MB_OK, IDOK);
end;
