; Build from an exact staging inventory. Never sweep application or user directories.
[Setup]
AppId=Lumen.Rune
AppName=Lumen Rune
AppVersion={#Version}
AppPublisher=Lumen
DefaultDirName={localappdata}\Programs\Lumen
DisableProgramGroupPage=yes
CreateUninstallRegKey=not IsIsolated
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
OutputDir={#Out}
OutputBaseFilename=Lumen-Setup-{#Version}-windows-x64
SetupIconFile={#Icon}
UninstallDisplayIcon={app}\Lumen-Rune.exe
WizardStyle=modern
Compression=lzma2/fast
SolidCompression=yes
CloseApplications=no
RestartApplications=no
ShowLanguageDialog=no
LanguageDetectionMethod=uilanguage
DisableDirPage=no
DirExistsWarning=no
SetupLogging=no

[Languages]
Name: "zh"; MessagesFile: "{#Chinese}"
Name: "en"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
zh.Full=完整安装
en.Full=Full installation
zh.Core=仅核心环境（终端、Neovim、LazyVim 与原生预览）
en.Core=Core with Neovim, LazyVim and native previews
zh.Custom=自定义组件
en.Custom=Choose components
zh.Editor=Neovim 与 LazyVim（论文编辑、公式和图片预览）
en.Editor=Neovim and LazyVim (editing and previews)
zh.Files=Yazi 文件管理器
en.Files=Yazi file manager
zh.Chat=Lcode（集成 OpenCode）
en.Chat=Lcode (integrated OpenCode)
zh.Conflict=请选择空目录或已安装 Lumen Rune 的目录。请先关闭 Lumen 和所有内置工具。
en.Conflict=Choose an empty folder or an existing Lumen Rune installation. Close Lumen and its tools first.

[Types]
Name: "full"; Description: "{cm:Full}"
Name: "minimal"; Description: "{cm:Core}"
Name: "custom"; Description: "{cm:Custom}"; Flags: iscustom

[Components]
Name: "core"; Description: "Lumen Rune"; Types: full minimal custom; Flags: fixed
Name: "nvim"; Description: "{cm:Editor}"; Types: full minimal custom; Flags: fixed
Name: "yazi"; Description: "{cm:Files}"; Types: full
Name: "lcode"; Description: "{cm:Chat}"; Types: full

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Icons]
Name: "{userprograms}\Lumen Rune"; Filename: "{app}\Lumen-Rune.exe"; Check: not IsIsolated
Name: "{userdesktop}\Lumen Rune"; Filename: "{app}\Lumen-Rune.exe"; Tasks: desktopicon; Check: not IsIsolated

[Run]
Filename: "{app}\Lumen-Rune.exe"; Description: "{cm:LaunchProgram,Lumen Rune}"; Flags: nowait postinstall skipifsilent; Check: not IsIsolated

#include "inventory.iss"

; Only the three obsolete binaries with verified alpha.16 hashes. Leave
; modified files, directories, old notices and personal configuration alone.
[InstallDelete]
Type: files; Name: "{app}\components\yazi.installed"; Components: not yazi; Check: MatchesPayload('components\yazi.installed','4e56ec91bc15134d249f7d785be2be0e913dd8818a474abeec1a6ad6de20fdaa')
Type: files; Name: "{app}\components\lcode.installed"; Components: not lcode; Check: MatchesPayload('components\lcode.installed','4e56ec91bc15134d249f7d785be2be0e913dd8818a474abeec1a6ad6de20fdaa')
Type: files; Name: "{app}\opencode\opencode.exe"; Check: OriginalTool('opencode','opencode.exe','1093e6b82461baa9452c548bd7559198bc1627769aefca0df91ff5b293b82f34')
Type: files; Name: "{app}\yazi\yazi.exe"; Check: OriginalTool('yazi','yazi.exe','314b30de6f68a783d1e89cdfa72b808495288a9a6f67085f5fe88c02c03044c8')
Type: files; Name: "{app}\yazi\ya.exe"; Check: OriginalTool('yazi','ya.exe','512ccfed7a956dc979e90a317590df150b7a021bf125778f566332d7343f4d88')

[Code]
function IsIsolated: Boolean;
begin
  Result := ExpandConstant('{param:ISOLATED|0}') = '1';
end;

function FileAttrs(Path: String): Integer;
  external 'GetFileAttributesW@kernel32.dll stdcall';

function PlainParents(Target: String): Boolean;
var
  Parent: String;
begin
  Result := False;
  Parent := ExtractFileDir(Target);
  while Length(Parent) >= Length(ExpandConstant('{app}')) do begin
    if (FileAttrs(Parent) and $400) <> 0 then exit;
    if ExtractFileDir(Parent) = Parent then exit;
    Parent := ExtractFileDir(Parent);
  end;
  Result := True;
end;

function MatchesPayload(Name, Digest: String): Boolean;
var
  Target: String;
begin
  Result := False;
  Target := AddBackslash(ExpandConstant('{app}')) + Name;
  if not PlainParents(Target) then exit;
  if (FileAttrs(Target) and $410) <> 0 then exit;
  try
    Result := CompareText(GetSHA256OfFile(Target), Digest) = 0;
  except
    Log('Previous tool unreadable. Leaving it in place.');
  end;
end;

procedure RemoveOwnedFile(Name, Digest: String);
var
  Target: String;
begin
  Target := AddBackslash(ExpandConstant('{app}')) + Name;
  if not FileExists(Target) then exit;
  if MatchesPayload(Name, Digest) then begin
    if not DeleteFile(Target) then
      Log('Unable to remove optional file: ' + Name);
  end else
    Log('Keeping modified or inaccessible optional file: ' + Name);
end;

procedure RemoveEmptyOwnedDir(Name: String);
var
  Dir: String;
begin
  Dir := AddBackslash(ExpandConstant('{app}')) + Name;
  if not PlainParents(Dir) then exit;
  if (FileAttrs(Dir) and $410) = $10 then
    RemoveDir(Dir);
end;

procedure CleanEmptyPluginDirs;
begin
#include "empty-dirs.iss"
end;

procedure CurUninstallStepChanged(Step: TUninstallStep);
begin
  if Step = usUninstall then begin
#include "uninstall.iss"
  end;
  if Step = usPostUninstall then begin
    CleanEmptyPluginDirs;
    { Setup has already retried this directory. Only remove it if empty. }
    if (FileAttrs(ExpandConstant('{app}')) and $410) = $10 then
      RemoveDir(ExpandConstant('{app}'));
  end;
end;

function OriginalTool(Dir, Name, Digest: String): Boolean;
begin
  Result := MatchesPayload(AddBackslash(Dir) + Name, Digest);
end;

function CreateHardLink(Name, Existing: String; Security: Integer): Boolean;
  external 'CreateHardLinkW@kernel32.dll stdcall';
function ReplaceLink(Existing, Target: String; Flags: Integer): Boolean;
  external 'MoveFileExW@kernel32.dll stdcall';

procedure LinkWorker(Name: String);
var
  Target, Temp: String;
begin
  Target := ExpandConstant('{app}\bin\') + Name + '.exe';
  Temp := Target + '.lumen-link';
  { Keep the regular copy installed by Setup on volumes without hard links. }
  if CreateHardLink(Temp, ExpandConstant('{app}\bin\lumen-preview.exe'), 0) then
    if not ReplaceLink(Temp, Target, 1) then DeleteFile(Temp);
end;

procedure CurStepChanged(Step: TSetupStep);
begin
  if Step = ssPostInstall then begin
    if not (WizardIsComponentSelected('yazi') and WizardIsComponentSelected('lcode')) then
      CleanEmptyPluginDirs;
    LinkWorker('lumen');
    LinkWorker('lumen-media');
    LinkWorker('lumen-rich');
  end;
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Root: String;
  Found: TFindRec;
begin
  Result := '';
  Root := AddBackslash(WizardDirValue);
  if DirExists(Root) and not (FileExists(Root + 'components.json') and
      FileExists(Root + 'manifest.json') and FileExists(Root + 'Lumen-Rune.exe')) then
    if FindFirst(Root + '*', Found) then begin
      try
        repeat
          if (Found.Name <> '.') and (Found.Name <> '..') then begin
            Result := CustomMessage('Conflict');
            exit;
          end;
        until not FindNext(Found);
      finally
        FindClose(Found);
      end;
    end;
end;
