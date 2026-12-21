Set fso = CreateObject("Scripting.FileSystemObject")
Set shell = CreateObject("WScript.Shell")
dir = fso.GetParentFolderName(WScript.ScriptFullName)
relExe = dir & "\src-tauri\target\release\seroma.exe"
dbgExe = dir & "\src-tauri\target\debug\seroma.exe"

If fso.FileExists(relExe) Then
    shell.CurrentDirectory = dir
    shell.Run """" & relExe & """", 1, False
ElseIf fso.FileExists(dbgExe) Then
    shell.CurrentDirectory = dir
    shell.Run """" & dbgExe & """", 1, False
Else
    MsgBox "Executavel seroma.exe nao encontrado. Rode: npm run tauri build", vbExclamation, "SEROMA"
End If
