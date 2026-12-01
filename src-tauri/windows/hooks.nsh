; Installer hooks for the Windows (NSIS) bundle.

!define OLD_NAME "Ethiopic Font Editor"

; Explorer thumbnails for .kid files (hohe_thumbnail.dll). The class id is
; CLSID_STR in crates/hohe-thumbnail; the other GUID is Windows' own key for
; thumbnail providers.
!define THUMB_CLSID "{6F1C5D9A-3B7E-4C2A-9E1D-8A4B2C7F0E53}"
!define THUMB_KEY "{e357fccd-a995-4576-b01f-234630154e96}"

!macro NSIS_HOOK_POSTINSTALL
  ; Hohe used to be called "Ethiopic Font Editor". Tidy away what that name
  ; left behind: its Start menu and desktop shortcuts and its entry in
  ; Installed apps.
  ;
  ; Never run the old uninstaller or delete the old folder: an update can
  ; install Hohe into the old app's folder, and removing that folder removes
  ; Hohe itself (this happened with 0.1.9).
  Delete "$SMPROGRAMS\${OLD_NAME}.lnk"
  Delete "$DESKTOP\${OLD_NAME}.lnk"
  DeleteRegKey HKCU "Software\Microsoft\Windows\CurrentVersion\Uninstall\${OLD_NAME}"

  ; Show .kid thumbnails in Explorer.
  WriteRegStr HKCU "Software\Classes\CLSID\${THUMB_CLSID}" "" "Hohe project thumbnail"
  WriteRegStr HKCU "Software\Classes\CLSID\${THUMB_CLSID}\InprocServer32" "" "$INSTDIR\hohe_thumbnail.dll"
  WriteRegStr HKCU "Software\Classes\CLSID\${THUMB_CLSID}\InprocServer32" "ThreadingModel" "Apartment"
  WriteRegStr HKCU "Software\Classes\.kid\ShellEx\${THUMB_KEY}" "" "${THUMB_CLSID}"
  ; Tell Explorer file associations changed, so it picks the handler up.
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend

!macro NSIS_HOOK_PREUNINSTALL
  DeleteRegKey HKCU "Software\Classes\.kid\ShellEx\${THUMB_KEY}"
  DeleteRegKey HKCU "Software\Classes\CLSID\${THUMB_CLSID}"
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend
