@echo off
rem Build WindowArranger.exe with the C# compiler that ships with Windows (.NET Framework 4.x).
rem Bien dich WindowArranger.exe bang trinh bien dich C# co san trong Windows (.NET Framework 4.x).
cd /d "%~dp0"
"%WINDIR%\Microsoft.NET\Framework64\v4.0.30319\csc.exe" /nologo /target:winexe /optimize+ /out:WindowArranger.exe /r:System.Windows.Forms.dll /r:System.Drawing.dll /r:System.Core.dll SapXep.cs || exit /b 1
echo OK
