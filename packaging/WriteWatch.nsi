Unicode True
Name "WriteWatch"
OutFile "..\dist\WriteWatch-Setup.exe"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\WriteWatch"
Icon "..\assets\writewatch.ico"
Page directory
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles
Section
  SetOutPath "$INSTDIR"
  File "..\dist\WriteWatch\WriteWatch.exe"
  File "..\README.md"
  SetOutPath "$INSTDIR\screenshots"
  File "..\screenshots\dark-dashboard.png"
  File "..\screenshots\task-manager.png"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\WriteWatch.lnk" "$INSTDIR\WriteWatch.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\WriteWatchRust" "DisplayName" "WriteWatch"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\WriteWatchRust" "UninstallString" '"$INSTDIR\Uninstall.exe"'
SectionEnd
Section "Uninstall"
  Delete "$SMPROGRAMS\WriteWatch.lnk"
  Delete "$INSTDIR\WriteWatch.exe"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\screenshots\dark-dashboard.png"
  Delete "$INSTDIR\screenshots\task-manager.png"
  RMDir "$INSTDIR\screenshots"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\WriteWatchRust"
  ReadRegStr $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "WriteWatchRust"
  StrCmp $0 '"$INSTDIR\WriteWatch.exe"' 0 +2
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "WriteWatchRust"
SectionEnd
