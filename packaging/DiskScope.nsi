Unicode True
Name "DiskScope"
OutFile "..\dist\DiskScope-Setup.exe"
RequestExecutionLevel user
InstallDir "$LOCALAPPDATA\Programs\DiskScope"
Icon "..\assets\diskscope.ico"
Page directory
Page instfiles
UninstPage uninstConfirm
UninstPage instfiles
Section
  SetOutPath "$INSTDIR"
  File "..\dist\DiskScope\DiskScope.exe"
  File "..\README.md"
  SetOutPath "$INSTDIR\screenshots"
  File "..\screenshots\dark-dashboard.png"
  File "..\screenshots\task-manager.png"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\DiskScope.lnk" "$INSTDIR\DiskScope.exe"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DiskScopeRust" "DisplayName" "DiskScope"
  WriteRegStr HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DiskScopeRust" "UninstallString" '"$INSTDIR\Uninstall.exe"'
SectionEnd
Section "Uninstall"
  Delete "$SMPROGRAMS\DiskScope.lnk"
  Delete "$INSTDIR\DiskScope.exe"
  Delete "$INSTDIR\README.md"
  Delete "$INSTDIR\screenshots\dark-dashboard.png"
  Delete "$INSTDIR\screenshots\task-manager.png"
  RMDir "$INSTDIR\screenshots"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\DiskScopeRust"
  ReadRegStr $0 HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "DiskScopeRust"
  StrCmp $0 '"$INSTDIR\DiskScope.exe"' 0 +2
  DeleteRegValue HKCU "Software\Microsoft\Windows\CurrentVersion\Run" "DiskScopeRust"
SectionEnd
