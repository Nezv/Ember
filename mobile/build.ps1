$ErrorActionPreference = "Stop"
$origin = "$PSScriptRoot/../../Android/remote/app"
$dest = "$PSScriptRoot/../builds/workstation-app"
New-Item -ItemType Directory -Force "$dest/app" | Out-Null
Copy-Item "$origin/*.kts","$origin/gradle.properties","$origin/gradlew.bat","$origin/local.properties" $dest -Force
Copy-Item "$origin/gradle" $dest -Recurse -Force
Copy-Item "$origin/app/*.kts","$origin/app/*.pro" "$dest/app" -Force
Copy-Item "$origin/app/src" "$dest/app" -Recurse -Force
$main = "$dest/app/src/main"
Copy-Item "$PSScriptRoot/Orchestration.kt","$PSScriptRoot/ChatInput.kt" "$main/java/dev/antigravity/remote" -Force
Push-Location $dest
try { .\gradlew.bat assembleRelease; exit $LASTEXITCODE } finally { Pop-Location }




