@echo off
setlocal
call "%WX_VS%" -no_logo -arch=amd64 -host_arch=amd64 || exit /b 1
where rc.exe || exit /b 1
python -B recette-mac\ag\candidat.py windows || exit /b 1
