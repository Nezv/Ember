# Adaptive terminal mark. The foreground stays inside Android's safe circle.
@"
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="108dp" android:height="108dp" android:viewportWidth="108" android:viewportHeight="108">
    <path android:strokeColor="#FFFFFF" android:strokeWidth="4.4" android:strokeLineJoin="round"
        android:strokeLineCap="round" android:fillColor="#00000000"
        android:pathData="M39,30 H69 Q79,30 79,40 V68 Q79,78 69,78 H39 Q29,78 29,68 V40 Q29,30 39,30 Z M41,45 L50,54 L41,63 M57,63 H67" />
</vector>
"@ | Set-Content "$main/res/drawable/ic_fg.xml"
@"
<vector xmlns:android="http://schemas.android.com/apk/res/android"
 android:width="24dp" android:height="24dp" android:viewportWidth="24" android:viewportHeight="24">
 <path android:fillColor="#00000000" android:strokeColor="#161616" android:strokeWidth="1.75"
 android:strokeLineCap="round" android:strokeLineJoin="round"
 android:pathData="M10,2 H14 L14.7,4.3 L16.6,5.4 L19,4.9 L21,8.4 L19.4,10.3 V13.7 L21,15.6 L19,19.1 L16.6,18.6 L14.7,19.7 L14,22 H10 L9.3,19.7 L7.4,18.6 L5,19.1 L3,15.6 L4.6,13.7 V10.3 L3,8.4 L5,4.9 L7.4,5.4 L9.3,4.3 Z M15.3,12 A3.3,3.3 0,1 1,8.7,12 A3.3,3.3 0,1 1,15.3,12"/>
</vector>
"@ | Set-Content "$main/res/drawable/configuration.xml"
$legacy = "$main/java/dev/antigravity/remote/MainActivity.kt"
(Get-Content $legacy -Raw).Replace('text = "Antigravity"', 'text = "Workstation"').Replace('What should Antigravity work on?', 'What should Workstation work on?') | Set-Content $legacy
(Get-Content "$main/res/drawable/ic_fg.xml" -Raw).Replace('108dp','44dp').Replace('android:viewportWidth="108" android:viewportHeight="108"','android:viewportWidth="84" android:viewportHeight="84"').Replace('<path ','<group android:translateX="-12" android:translateY="-12"><path ').Replace('</vector>','</group></vector>') | Set-Content "$main/res/drawable/terminal.xml"

$night = "$main/res/values-night"
New-Item -ItemType Directory -Force $night | Out-Null
$names = @('ivory','surface','slate','muted','line','line_strong','clay','clay_tint','clay_line','oat','card','sky','sky_tint','green','green_tint','red','red_tint','icon_bg')
$light = @('FFFFFF','FFFFFF','161616','626262','DEDEDE','C6C6C6','161616','E7E7E7','C6C6C6','E7E7E7','F4F4F4','444444','F4F4F4','383838','F4F4F4','161616','E7E7E7','161616')
$dark = @('0C0C0C','242424','F2F2F2','A6A6A6','2C2C2C','4A4A4A','F2F2F2','242424','4A4A4A','242424','161616','DCDCDC','242424','DDDDDD','242424','FFFFFF','242424','161616')
foreach ($mode in 'values','values-night') {
    $palette = if ($mode -eq 'values') { $light } else { $dark }
    $rows = for ($i=0;$i -lt $names.Count;$i++) { '<color name="' + $names[$i] + '">#' + $palette[$i] + '</color>' }
    "<resources>`n$($rows -join [Environment]::NewLine)`n</resources>" | Set-Content "$main/res/$mode/colors.xml"
}
(Get-Content "$main/res/values/themes.xml" -Raw).Replace('DeviceDefault.Light.','DeviceDefault.').Replace('>true</item>', '>false</item>').Replace('windowNoTitle">false','windowNoTitle">true') | Set-Content "$night/themes.xml"
$src = "$main/java/dev/antigravity/remote"
$contextOverride = @"
    override fun attachBaseContext(base:android.content.Context) {
        val night=base.getSharedPreferences("ember",0).getBoolean("dark",false)
        val config=android.content.res.Configuration(base.resources.configuration)
        config.uiMode=(config.uiMode and 0x30.inv()) or (if(night) 0x20 else 0x10)
        super.attachBaseContext(base.createConfigurationContext(config))
    }
"@
foreach ($activity in 'Orchestration','MainActivity','ChatActivity','ImageViewerActivity') {
    $file = "$src/$activity.kt"
    (Get-Content $file -Raw).Replace('    override fun onCreate(', $contextOverride + [Environment]::NewLine + '    override fun onCreate(').Replace('UiKit.enableEdgeToEdge(window)', 'UiKit.enableEdgeToEdge(window, resources.configuration.uiMode and 48 != 32)') | Set-Content $file
}
