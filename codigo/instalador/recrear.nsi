; Instalador de Recrear para Windows (NSIS 3). Se instala para el usuario actual, sin permisos de administrador.
; makensis /DORIGEN=carpeta_con_los_exe /DSALIDA=Recrear-instalador.exe recrear.nsi
Unicode true
SetCompressor /SOLID lzma
RequestExecutionLevel user
!include "MUI2.nsh"

!ifndef VERSION
  !define VERSION "0.6.0-rc.2"
!endif
!ifndef SALIDA
  !define SALIDA "Recrear-instalador.exe"
!endif

Name "Recrear"
OutFile "${SALIDA}"
InstallDir "$LOCALAPPDATA\Programs\Recrear"
InstallDirRegKey HKCU "Software\Recrear" "Carpeta"
BrandingText "Recrear ${VERSION}"

!define MUI_ICON "${NSISDIR}\Contrib\Graphics\Icons\modern-install.ico"
!define MUI_UNICON "${NSISDIR}\Contrib\Graphics\Icons\modern-uninstall.ico"
!define MUI_FINISHPAGE_RUN "$INSTDIR\Recrear.exe"
!define MUI_FINISHPAGE_RUN_TEXT "Abrir Recrear"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "Spanish"

Section "Recrear"
  SetOutPath "$INSTDIR"
  File "${ORIGEN}\Recrear.exe"
  File "${ORIGEN}\LeerPagina.exe"
  !ifndef SIN_AVX2
  File /nonfatal "${ORIGEN}\Recrear-avx2.exe"
  !endif
  File "${ORIGEN}\LICENCIA-Inter.txt"
  File "${ORIGEN}\LICENCIA-OpenMoji.txt"
  ; las librerías de Visual C++ que usa el programa (para que abra en un Windows recién instalado)
  File /nonfatal "${ORIGEN}\*.dll"
  ; la edición de texto: las fuentes libres (cada una con su licencia) y los idiomas del lector (inglés y español)
  SetOutPath "$INSTDIR\fuentes"
  File /r "${ORIGEN}\fuentes\*.*"
  SetOutPath "$INSTDIR\tessdata"
  File "${ORIGEN}\tessdata\eng.traineddata"
  File "${ORIGEN}\tessdata\spa.traineddata"
  ; el segundo lector de texto (PP-OCRv5 latín en ONNX, Apache 2.0)
  SetOutPath "$INSTDIR\modelos"
  File /r "${ORIGEN}\modelos\*.*"
  SetOutPath "$INSTDIR\herramientas"
  File "${ORIGEN}\herramientas\instalar_taller.ps1"
  SetOutPath "$INSTDIR\herramientas\taller"
  File "${ORIGEN}\herramientas\taller\*.py"
  File "${ORIGEN}\herramientas\taller\*.ps1"
  File "${ORIGEN}\herramientas\taller\*.txt"
  File "${ORIGEN}\herramientas\taller\*.json"
  SetOutPath "$INSTDIR"
  WriteUninstaller "$INSTDIR\Desinstalar Recrear.exe"
  CreateShortcut "$SMPROGRAMS\Recrear.lnk" "$INSTDIR\Recrear.exe"
  CreateShortcut "$SMPROGRAMS\Recrear - Preparar Taller.lnk" "$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" '-NoProfile -NoExit -File "$INSTDIR\herramientas\instalar_taller.ps1"' "$INSTDIR\Recrear.exe"
  WriteRegStr HKCU "Software\Recrear" "Carpeta" "$INSTDIR"
  ; «Aplicaciones instaladas» de Windows
  !define CLAVE "Software\Microsoft\Windows\CurrentVersion\Uninstall\Recrear"
  WriteRegStr HKCU "${CLAVE}" "DisplayName" "Recrear"
  WriteRegStr HKCU "${CLAVE}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${CLAVE}" "Publisher" "Xavi"
  WriteRegStr HKCU "${CLAVE}" "DisplayIcon" "$INSTDIR\Recrear.exe"
  WriteRegStr HKCU "${CLAVE}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${CLAVE}" "UninstallString" '"$INSTDIR\Desinstalar Recrear.exe"'
  WriteRegStr HKCU "${CLAVE}" "QuietUninstallString" '"$INSTDIR\Desinstalar Recrear.exe" /S'
  WriteRegDWORD HKCU "${CLAVE}" "NoModify" 1
  WriteRegDWORD HKCU "${CLAVE}" "NoRepair" 1
SectionEnd

Section "Uninstall"
  Delete "$INSTDIR\Recrear.exe"
  Delete "$INSTDIR\LeerPagina.exe"
  Delete "$INSTDIR\Recrear-avx2.exe"
  Delete "$INSTDIR\LICENCIA-Inter.txt"
  Delete "$INSTDIR\LICENCIA-OpenMoji.txt"
  Delete "$INSTDIR\herramientas\instalar_taller.ps1"
  RMDir /r "$INSTDIR\herramientas\taller"
  RMDir "$INSTDIR\herramientas"
  Delete "$INSTDIR\Taller local.lnk"
  Delete "$INSTDIR\Páginas históricas.lnk"
  Delete "$INSTDIR\Lectura de PDF.lnk"
  Delete "$INSTDIR\Palabras impresas.lnk"
  Delete "$SMPROGRAMS\Recrear - Preparar Taller.lnk"
  Delete "$INSTDIR\*.dll"
  RMDir /r "$INSTDIR\fuentes"
  RMDir /r "$INSTDIR\tessdata"
  RMDir /r "$INSTDIR\modelos"
  Delete "$INSTDIR\Desinstalar Recrear.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Recrear.lnk"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\Recrear"
  DeleteRegKey HKCU "Software\Recrear"
SectionEnd
