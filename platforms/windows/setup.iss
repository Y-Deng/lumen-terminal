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
zh.Core=仅终端与原生预览
en.Core=Terminal and native previews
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
Name: "core"; Description: "{cm:Core}"; Types: full minimal custom; Flags: fixed
Name: "nvim"; Description: "{cm:Editor}"; Types: full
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

[Code]
function IsIsolated: Boolean;
begin
  Result := ExpandConstant('{param:ISOLATED|0}') = '1';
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
