#define AppName "NoiseGen"
#define AppVersion "0.1.0"

[Setup]
AppId={{7737704B-DC0F-43A9-9E3D-66A77C1CB174}
AppName={#AppName}
AppVersion={#AppVersion}
DefaultDirName={localappdata}\Programs\NoiseGen
DefaultGroupName=NoiseGen
PrivilegesRequired=lowest
OutputDir=target
OutputBaseFilename=NoiseGen-Setup
Compression=lzma2
SolidCompression=yes
SetupIconFile=target\noisegen.ico
UninstallDisplayIcon={app}\noisegen.exe

[Files]
Source: "target\release\noisegen.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\NoiseGen"; Filename: "{app}\noisegen.exe"

[Code]
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  StartupCommand: String;
begin
  if CurUninstallStep = usUninstall then
  begin
    if RegQueryStringValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'NoiseGen', StartupCommand) then
      if CompareText(StartupCommand, '"' + ExpandConstant('{app}\noisegen.exe') + '"') = 0 then
        RegDeleteValue(HKCU, 'Software\Microsoft\Windows\CurrentVersion\Run', 'NoiseGen');
    RegDeleteValue(HKCU, 'Software\NoiseGen', 'Colour');
  end;
end;
