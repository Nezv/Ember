package dev.antigravity.remote

import android.app.Activity
import android.app.AlertDialog
import android.app.Dialog
import android.content.Context
import android.content.Intent
import android.content.res.Configuration
import android.graphics.BitmapFactory
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.os.Bundle
import android.os.Handler
import android.os.Looper
import android.text.Editable
import android.text.InputType
import android.text.SpannableString
import android.text.Spanned
import android.text.TextUtils
import android.text.TextWatcher
import android.text.style.BackgroundColorSpan
import android.text.style.ForegroundColorSpan
import android.text.style.StyleSpan
import android.util.Base64
import android.view.Gravity
import android.view.View
import android.view.WindowInsets
import android.view.inputmethod.InputMethodManager
import android.widget.EditText
import android.widget.ImageButton
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import android.widget.Toast
import org.json.JSONArray
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.Proxy
import java.net.URL
import java.util.concurrent.Executors

class Orchestration : Activity() {
    private val io = Executors.newFixedThreadPool(4)
    private val photos = Executors.newFixedThreadPool(2)
    private val timer = Handler(Looper.getMainLooper())
    private val prefs by lazy { Prefs(this) }
    private val draft by lazy { getSharedPreferences("ember", MODE_PRIVATE) }
    private val dark by lazy { draft.getBoolean("dark", false) }

    private val ink get() = getColor(R.color.slate)
    private val grey get() = getColor(R.color.muted)
    private val panel get() = getColor(R.color.card)
    private val surface get() = getColor(R.color.surface)
    private val paper get() = getColor(R.color.ivory)
    private val tint get() = getColor(R.color.oat)
    private val lineColor get() = getColor(R.color.line)
    private val cmdHighlightBg get() = if (dark) 0xFF3A3A3A.toInt() else 0xFFE6E6E6.toInt()

    private lateinit var feed: LinearLayout
    private lateinit var scroll: ScrollView
    private lateinit var status: TextView
    private lateinit var input: ChatInput
    private lateinit var preview:ImageView
    private var photo:String?=null
    private var loadingPhoto=false
    private fun clearPhoto() {
        photo=null;preview.setImageDrawable(null);preview.visibility=View.GONE
    }
    private fun attach(uri:android.net.Uri,release:()->Unit) {
        if(pending || loadingPhoto) {release();return}
        loadingPhoto=true
        val target=role
        photos.execute {
            val decoded=runCatching {input.decode(uri)}
            runCatching {release()}
            runOnUiThread {
                loadingPhoto=false
                if(isDestroyed || role!=target) return@runOnUiThread
                decoded.onSuccess { (bmp,value) ->
                    photo=value; preview.setImageBitmap(bmp);preview.visibility=View.VISIBLE
                }.onFailure { Toast.makeText(this,"Could not open pasted image",Toast.LENGTH_SHORT).show() }
            }
        }
    }

    private lateinit var send: TextView
    private lateinit var stop: TextView
    private lateinit var composer: LinearLayout
    private val nav = mutableListOf<View>()

    private var role = "Orchestration"
    private var model = "auto"
    private var weekly = "Checking weekly allowance"
    private var effort = "high"
    private var active = false
    private var pending = false
    private var polling = false
    private var usb = true
    private var generation = 0
    private var last: String? = null
    private var lastJobs = ""
    private var lastCtxLabel = ""

    private val poll = Runnable { request("chat") }
    private val terminalStates = setOf("passed", "changes requested", "unverified", "interrupted", "failed", "cancelled")
    private val cmdRegex = Regex("""^\s*(\$(?:plan|dispatch|reset))(?=\s|$)""", RegexOption.IGNORE_CASE)

    private fun dp(n: Int) = (n * resources.displayMetrics.density).toInt()
    private fun shape(c: Int, radius: Int = 18) = GradientDrawable().apply {
        setColor(c)
        cornerRadius = dp(radius).toFloat()
    }
    private fun outlinedShape(fill: Int, stroke: Int, radius: Int = 18) = GradientDrawable().apply {
        setColor(fill)
        setStroke(dp(1), stroke)
        cornerRadius = dp(radius).toFloat()
    }
    private fun View.pad(x: Int, y: Int) = setPadding(dp(x), dp(y), dp(x), dp(y))
    private fun column() = LinearLayout(this).apply { orientation = LinearLayout.VERTICAL }
    private fun row() = LinearLayout(this).apply { gravity = Gravity.CENTER_VERTICAL }
    private fun label(s: String, size: Int = 14, c: Int = ink, bold: Boolean = false) = TextView(this).apply {
        text = s
        textSize = size.toFloat()
        setTextColor(c)
        if (bold) setTypeface(typeface, Typeface.BOLD)
        setLineSpacing(dp(2).toFloat(), 1.09f)
    }
    private fun flex() = LinearLayout.LayoutParams(0, -2, 1f)
    private fun action(s: String, click: () -> Unit) = label(s, 14, ink, true).apply {
        pad(12, 10)
        minHeight = dp(44)
        gravity = Gravity.CENTER
        setOnClickListener { click() }
    }

    private fun applyCommandSpans(editable: Editable) {
        editable.getSpans(0, editable.length, Any::class.java)
            .filter { it is CmdSpan }
            .forEach { editable.removeSpan(it) }
        val match = cmdRegex.find(editable.toString()) ?: return
        val group = match.groups[1] ?: return
        editable.setSpan(CmdBoldSpan(), group.range.first, group.range.last + 1, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        editable.setSpan(CmdFgSpan(ink), group.range.first, group.range.last + 1, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        editable.setSpan(CmdBgSpan(cmdHighlightBg), group.range.first, group.range.last + 1, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
    }

    private fun formatCommandText(raw: String): CharSequence {
        val match = cmdRegex.find(raw) ?: return raw
        val group = match.groups[1] ?: return raw
        return SpannableString(raw).apply {
            setSpan(StyleSpan(Typeface.BOLD), group.range.first, group.range.last + 1, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
            setSpan(ForegroundColorSpan(ink), group.range.first, group.range.last + 1, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
            setSpan(BackgroundColorSpan(cmdHighlightBg), group.range.first, group.range.last + 1, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
        }
    }

    private interface CmdSpan
    private class CmdBoldSpan : StyleSpan(Typeface.BOLD), CmdSpan
    private class CmdFgSpan(color: Int) : ForegroundColorSpan(color), CmdSpan
    private class CmdBgSpan(color: Int) : BackgroundColorSpan(color), CmdSpan

    override fun attachBaseContext(base: Context) {
        val night = base.getSharedPreferences("ember", 0).getBoolean("dark", false)
        val config = Configuration(base.resources.configuration)
        config.uiMode = (config.uiMode and 0x30.inv()) or (if (night) 0x20 else 0x10)
        super.attachBaseContext(base.createConfigurationContext(config))
    }

    override fun onCreate(saved: Bundle?) {
        super.onCreate(saved)
        project=draft.getString("project","").orEmpty()
        projectName=draft.getString("projectName","Ember") ?: "Ember"
        role = saved?.getString("role") ?: "Orchestration"
        usb = draft.getBoolean("usb", true)
        handlePairingIntent(intent)

        val root = column().apply {
            setBackgroundColor(paper)
            setOnApplyWindowInsetsListener { v, i ->
                if (Build.VERSION.SDK_INT >= 30) {
                    val b = i.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.ime())
                    v.setPadding(b.left, b.top, b.right, b.bottom)
                }
                i
            }
        }

        val header = row().apply { pad(17, 10) }
        header.addView(ImageView(this).apply {
            setImageResource(R.drawable.terminal)
            background = shape(ink, 12)
            setColorFilter(paper)
        }, LinearLayout.LayoutParams(dp(42), dp(42)))

        val wordmark = column().apply { pad(12, 0) }
        brand = label("Workstation", 24, ink, true).apply {
            typeface = Typeface.create("serif", Typeface.BOLD)
            letterSpacing = -0.035f
            isSingleLine = true
            ellipsize = TextUtils.TruncateAt.END
        }
        wordmark.addView(brand)
        wordmark.addView(label("REMOTE ACCESS", 10, grey, true).apply { letterSpacing = 0.19f })
        header.addView(wordmark, flex())

        header.addView(ImageButton(this).apply {
            setImageResource(R.drawable.configuration)
            setColorFilter(ink)
            background = shape(panel, 24)
            contentDescription = "Configuration"
            setOnClickListener { settingsPage() }
        }, LinearLayout.LayoutParams(dp(46), dp(46)))
        root.addView(header)

        root.addView(seats(), LinearLayout.LayoutParams(-1, -2).apply { setMargins(dp(14), dp(2), dp(14), dp(4)) })
        title()

        // Shown only when something is wrong (offline, a failed action).
        status = label("", 12, ink).apply {
            pad(12, 6)
            gravity = Gravity.CENTER
            maxLines = 2
            ellipsize = TextUtils.TruncateAt.END
            visibility = View.GONE
        }
        root.addView(status)

        feed = column().apply { pad(16, 10) }
        scroll = ScrollView(this).apply { addView(feed) }
        root.addView(scroll, LinearLayout.LayoutParams(-1, 0, 1f))

        usagePanel=column().apply { pad(14,0); visibility=View.GONE }
        root.addView(usagePanel,LinearLayout.LayoutParams(-1,0,1f))
        val bar = row().apply {
            pad(8, 6)
            background = outlinedShape(surface, tint, 28)
            elevation = dp(2).toFloat()
        }
        composer = bar
        preview=ImageView(this).apply {
            visibility=View.GONE;contentDescription="Remove attachment"
            setOnClickListener {clearPhoto()}
        }
        root.addView(preview,LinearLayout.LayoutParams(dp(84),dp(74)).apply {leftMargin=dp(16)})
        bar.addView(action("+") {
            if(!input.pastePicture()) Toast.makeText(this,"Copy a picture first",Toast.LENGTH_SHORT).show()
        }.apply {contentDescription="Paste clipboard image";textSize=22f;pad(9,4)})
        input=ChatInput(this,::attach).apply {
            isSaveEnabled=false
            importantForAutofill=View.IMPORTANT_FOR_AUTOFILL_NO

            hint = if (role == "Evaluator") "Message evaluator…" else "Message orchestrator…"
            setTextColor(ink)
            setHintTextColor(grey)
            textSize = 15.5f
            background = null
            pad(12, 10)
            maxLines = 6
            addTextChangedListener(object : TextWatcher {
                override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) {}
                override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) {}
                override fun afterTextChanged(s: Editable?) {
                    if (s != null) applyCommandSpans(s)
                }
            })
            text?.let { applyCommandSpans(it) }
        }
        bar.addView(input, flex())

        stop = action("Stop") { request("interrupt") }.apply { visibility = View.GONE }
        bar.addView(stop)

        send = action("Send") { handleSend() }.apply {
            background = shape(ink, 22)
            setTextColor(paper)
        }
        bar.addView(send, LinearLayout.LayoutParams(-2, -2).apply { leftMargin = dp(6) })
        root.addView(bar, LinearLayout.LayoutParams(-1, -2).apply { setMargins(dp(12), dp(6), dp(12), dp(2)) })

        root.addView(tabs(),LinearLayout.LayoutParams(-1,-2))
        setContentView(root)
        saved?.getString("page")?.let {
            if (it!="Chat") navigate(it, report=saved.getString("report",""))
        }
        if (saved?.getBoolean("settings") == true) settingsPage()
        UiKit.enableEdgeToEdge(window, resources.configuration.uiMode and 48 != 32)
    }

    override fun onNewIntent(intent: Intent?) {
        super.onNewIntent(intent)
        if (intent != null && handlePairingIntent(intent)) {
            generation++
            polling = false
            last = null
            request("chat")
        }
    }

    private fun handlePairingIntent(intent: Intent): Boolean {
        val url = intent.getStringExtra("pair_url") ?: return false
        val tok = intent.getStringExtra("pair_token") ?: return false
        intent.removeExtra("pair_url")
        intent.removeExtra("pair_token")
        val err = Prefs.validateSafeUrl(url)
        if (err != null) {
            Toast.makeText(this, err, Toast.LENGTH_LONG).show()
            return false
        }
        prefs.baseUrl = url
        prefs.token = tok
        if (url.contains("127.0.0.1")) {
            usb = true
            draft.edit().putBoolean("usb", true).apply()
        }
        Toast.makeText(this, "Paired with $url", Toast.LENGTH_SHORT).show()
        return true
    }

    private fun handleSend() {
        val text = input.text.toString().trim()
        if (loadingPhoto || (text.isEmpty() && photo==null)) return
        if (text.equals("\$reset", ignoreCase = true)) {
            confirmReset()
            return
        }
        request("send", text, JSONObject().put("image",photo))
    }

    private fun confirmReset() {
        AlertDialog.Builder(this)
            .setTitle("Reset chat context?")
            .setMessage("Start a fresh context and keep the conversation visible.")
            .setNegativeButton("Cancel", null)
            .setPositiveButton("Reset") { _, _ ->
                request("send", "\$reset")
            }
            .show()
    }

    override fun onSaveInstanceState(out: Bundle) {
        out.putString("role", role)
        out.putString("page",page)
        out.putString("report",reportId)
        out.putBoolean("settings",settingsOpen)
        super.onSaveInstanceState(out)
    }

    // Learn the VPN address from the paired PC, without changing the selected transport.
    private fun checkLinks() {
        val pairing=prefs.token
        if (pairing.isEmpty()) return
        io.execute {
            val local=fetch("health","","Orchestration",true).getOrNull()
            val ip=local?.optString("tailscale").orEmpty()
            if (pairing!=prefs.token || isDestroyed) return@execute
            if (Prefs.isTailscaleIpv4(ip)) prefs.baseUrl="http://$ip:8766"
            val vpn=fetch("health","","Orchestration",false).getOrNull()
            android.util.Log.i("WorkstationLinks","USB="+(local?.optBoolean("ok")==true)+" Tailscale="+(vpn?.optBoolean("ok")==true))
        }
    }

    override fun onResume() {
        super.onResume()
        active = true
        checkLinks()
        if (!pending) {
            generation++
            polling = false
            request("chat")
        }
    }

    override fun onPause() {
        active = false
        timer.removeCallbacks(poll)
        super.onPause()
    }

    override fun onDestroy() {
        photos.shutdownNow()
        io.shutdown()
        super.onDestroy()
    }

    private fun bottom() {
        scroll.post { scroll.scrollTo(0, feed.height) }
    }

    private fun request(path: String, msg: String = "", payload: JSONObject? = null) {
        if (!active || pending || (path == "chat" && polling)) return
        timer.removeCallbacks(poll)
        if (path == "chat") {
            polling = true
        } else {
            pending = true
            send.isEnabled = false
            stop.isEnabled = false
            status.text = when (path) {
                "send" -> "Sending…"
                "reset" -> "Resetting orchestrator…"
                "job/cancel" -> "Cancelling job…"
                "job/delete" -> "Deleting job…"
                else -> "Updating…"
            }
        }
        val target = role
        val jobsView = page=="Threads"
        val scope=project
        val version = generation
        val cable = usb
        val reqPath = if (path!="chat") path else when(page) {
            "Projects" -> "workspaces"
            "Usage" -> "consumption"
            "Reports" -> "reports"
            "Report" -> "report"
            "Threads" -> "jobs"
            else -> "chat"
        }
        val body=(payload ?: JSONObject()).put("project",scope).put("report",reportId)
        io.execute {
            val result = fetch(reqPath, msg, target, cable, body)
            runOnUiThread {
                if (isDestroyed || generation != version) return@runOnUiThread
                if (path == "chat") {
                    polling = false
                } else {
                    pending = false
                    send.isEnabled = true
                    stop.isEnabled = true
                }
                if (target != role || jobsView != (page=="Threads")) {
                    request("chat")
                    return@runOnUiThread
                }
                result.onSuccess { data ->
                    status.visibility = View.GONE
                    if (reqPath=="workspaces") listing(data.getJSONArray("workspaces"))
                    else if (reqPath=="reports") listing(data.getJSONArray("reports"))
                    else if (reqPath=="consumption") renderUsage(data.getJSONObject("accounts"))
                    else if (reqPath=="report") {
                        status.text="Read only  ·  Tap Reports to return"
                        feed.removeAllViews()
                        markdown(feed,data.getString("markdown"),16)
                    } else if (path == "chat" && jobsView) {
                        showJobs(data.optJSONArray("jobs") ?: JSONArray())
                    } else if (path == "chat") {
                        model = data.optString("choice", "auto")
                        weekly=if(data.isNull("weekly")) "AGY weekly quota unavailable" else "AGY weekly remaining: "+data.optDouble("weekly").toInt()+"%"
                        effort = data.optString("effort", "high")
                        val ctx = data.optJSONObject("context")
                        lastCtxLabel = if (ctx != null && ctx.optInt("window") > 0) {
                            val usedK = ctx.optInt("used") / 1000
                            val win = ctx.optInt("window")
                            val winLbl = if (win >= 1_000_000) "${win / 1_000_000}M" else "${win / 1000}k"
                            "${usedK}k/$winLbl"
                        } else ""
                        val busy = data.optBoolean("busy")
                        stop.visibility = if (busy) View.VISIBLE else View.GONE
                        send.text = "Send"; send.isEnabled = !busy
                        val effLabel = if (effort == "xhigh") "XHigh" else effort.replaceFirstChar { it.uppercase() }
                        val parts = mutableListOf(
                            "● " + data.optString("state").replaceFirstChar { it.uppercase() },
                            (if(model=="auto") "Auto / " else "")+data.optString("model").replaceFirstChar { it.uppercase() } + " · " + effLabel,
                        )
                        if (lastCtxLabel.isNotEmpty()) parts.add(lastCtxLabel)
                        parts.add(if (usb) "USB" else "Tailscale")
                        status.text = parts.joinToString("   ·   ")
                        if(data.has("messages")) showMessages(data.getJSONArray("messages")) else showChat(data.optString("output"))
                    } else if (path == "send") {
                        if (input.text.toString().trim() == msg.trim()) {
                            clearPhoto()
                            input.text.clear()
                            bottom()
                        }
                    } else if (path == "reset") {
                        last = null
                        feed.removeAllViews()
                        input.text.clear()
                        Toast.makeText(
                            this,
                            "Orchestrator reset (#${data.optInt("thread_id")})",
                            Toast.LENGTH_SHORT,
                        ).show()
                    } else if (path == "job/cancel" || path == "job/delete") {
                        lastJobs = ""
                        Toast.makeText(this, if (path == "job/cancel") "Cancelled" else "Deleted", Toast.LENGTH_SHORT).show()
                    }
                }.onFailure { err ->
                    status.visibility = View.VISIBLE
                    status.text = if (err is IllegalStateException && !err.message.isNullOrBlank()) {
                        err.message
                    } else if (path != "chat") {
                        "Action failed • Check chat or connection"
                    } else if (prefs.token.isEmpty()) {
                        "Pair in Configuration"
                    } else if (usb) {
                        "USB offline • Check cable and bridge"
                    } else {
                        "Tailscale offline • Check VPN or switch to USB"
                    }
                    if (path != "chat") {
                        Toast.makeText(this, err.message ?: "Request failed", Toast.LENGTH_LONG).show()
                    }
                }
                if (active && !pending) {
                    val delay = when {
                        path != "chat" -> 200L
                        page=="Report" && result.isSuccess -> return@runOnUiThread
                        page=="Usage" -> 2500L
                        page!="Chat" -> 5000L
                        result.isSuccess -> 850L
                        else -> 4500L
                    }
                    timer.postDelayed(poll, delay)
                }
            }
        }
    }

    private val pages = listOf("Chat", "Projects", "Reports", "Usage")
    private var page = "Chat"
    private var project = ""
    private var projectName = "Ember"
    private lateinit var usagePanel: LinearLayout
    private lateinit var brand: TextView
    private val seatTabs = mutableListOf<TextView>()
    private var settingsOpen = false
    private val images = object : android.util.LruCache<String, android.graphics.Bitmap>(24 * 1024 * 1024) {
        override fun sizeOf(key: String, value: android.graphics.Bitmap) = value.byteCount
    }
    private var reportId = ""

    private fun title() {
        brand.text = if (page == "Chat") projectName else "Workstation"
        seatTabs.forEachIndexed { i, tab ->
            val selected = when (i) {
                0 -> page == "Chat" && role != "Evaluator"
                1 -> page == "Chat" && role == "Evaluator"
                else -> page == "Threads"
            }
            tab.isSelected = selected
            tab.setTextColor(if (selected) ink else grey)
            tab.background = if (selected) shape(surface, 22) else null
            tab.elevation = if (selected) dp(1).toFloat() else 0f
        }
    }

    // Orchestrator, Evaluator and Threads, under the header.
    private fun seats() = row().apply {
        background = shape(panel, 26)
        pad(4, 4)
        for (name in listOf("Orchestrator", "Evaluator", "Threads")) {
            val tab = action(name) {
                when (name) {
                    "Threads" -> navigate("Threads")
                    "Evaluator" -> navigate("Chat", seat = "Evaluator")
                    else -> navigate("Chat")
                }
            }.apply { pad(1, 6); textSize = 13f }
            seatTabs.add(tab)
            addView(tab, flex())
        }
    }

    private fun navigate(next: String, path: String = project, name: String = projectName,
                         seat: String = "Orchestration", report: String = "") {
        if (pending || loadingPhoto) return
        generation++
        polling = false
        page = next
        reportId = report
        if (next == "Chat" && (path != project || seat != role)) {
            clearPhoto()
            role = seat
            input.text.clear()
            project = path
            projectName = name
            draft.edit().putString("project",path).putString("projectName",name).apply()
            input.hint = if (role=="Evaluator") "Message evaluator…" else "Message orchestrator…"
        }
        if (next != "Chat") {
            input.clearFocus()
            getSystemService(InputMethodManager::class.java).hideSoftInputFromWindow(input.windowToken,0)
        }
        preview.visibility = if (photo!=null && next=="Chat") View.VISIBLE else View.GONE
        composer.visibility = if (next=="Chat") View.VISIBLE else View.GONE
        scroll.visibility = if (next=="Usage") View.GONE else View.VISIBLE
        usagePanel.visibility = if (next=="Usage") View.VISIBLE else View.GONE
        if (next=="Usage") renderUsage(JSONObject())
        last = null
        lastJobs = ""
        feed.removeAllViews()
        scroll.scrollTo(0,0)
        stop.visibility = View.GONE
        status.text = "Connecting…"
        title()
        nav.forEach { it.isSelected = it.contentDescription == next || (next=="Report" && it.contentDescription=="Reports"); it.invalidate() }
        request("chat")
    }

    @Deprecated("Classic activity navigation")
    override fun onBackPressed() {
        when (page) {
            "Report" -> navigate("Reports")
            "Chat" -> if (role=="Evaluator") navigate("Chat") else super.onBackPressed()
            else -> navigate("Chat")
        }
    }

    private fun tabs() = row().apply {
        pad(12, 3)
        pages.forEachIndexed { index, name ->
            val tab = object : View(this@Orchestration) {
                val brush = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG).apply {
                    strokeCap = android.graphics.Paint.Cap.ROUND
                    strokeJoin = android.graphics.Paint.Join.ROUND
                    strokeWidth = 1.8f
                }
                override fun onDraw(c: android.graphics.Canvas) {
                    c.translate(width/2f,height/2f)
                    val scale = resources.displayMetrics.density
                    c.scale(scale,scale)
                    if (isSelected || isPressed) {
                        brush.style = android.graphics.Paint.Style.FILL
                        brush.color = panel
                        c.drawRoundRect(-30f,-19f,30f,19f,19f,19f,brush)
                    }
                    brush.style = android.graphics.Paint.Style.STROKE
                    brush.color = if (isSelected) ink else grey
                    fun line(x:Int,y:Int,a:Int,b:Int) = c.drawLine(x.toFloat(),y.toFloat(),a.toFloat(),b.toFloat(),brush)
                    when (index) {
                        0 -> {
                            c.drawRoundRect(-10f,-9f,6f,4f,6f,6f,brush)
                            line(-7,3,-8,7); line(-8,7,-2,4)
                            c.drawArc(-2f,-3f,10f,9f,-55f,200f,false,brush)
                        }
                        1 -> {
                            c.drawRoundRect(-10f,-5f,10f,8f,3f,3f,brush)
                            line(-9,-5,-9,-8); line(-9,-8,-3,-8); line(-3,-8,0,-5)
                        }
                        2 -> {
                            c.drawRoundRect(-8f,-10f,8f,10f,3f,3f,brush)
                            line(-4,-4,4,-4); line(-4,0,4,0); line(-4,4,1,4)
                        }
                        3 -> {
                            brush.strokeWidth=3.5f
                            line(-7,7,-7,1); line(0,7,0,-8); line(7,7,7,-3)
                        }
                    }
                }
            }.apply {
                contentDescription=name
                tooltipText=name
                isSelected=page==name
                isFocusable=true
                setOnClickListener { navigate(name, seat = role) }
            }
            nav.add(tab)
            addView(tab,LinearLayout.LayoutParams(0,dp(48),1f))
        }
    }

    private fun listing(items: JSONArray) {
        val projects = page=="Projects"
        if (last==items.toString()) return
        last=items.toString()
        feed.removeAllViews()
        if (items.length()==0) feed.addView(label(if(projects) "No projects found." else "No reports yet.",16,grey))
        for (i in 0 until items.length()) {
            val item=items.getJSONObject(i)
            val name=item.getString(if(projects) "name" else "title")
            val path=item.optString("path")
            if (projects) {
                if (i > 0) feed.addView(View(this).apply { setBackgroundColor(lineColor) }, LinearLayout.LayoutParams(-1, dp(1)))
                feed.addView(label(name, 16, ink, path == project).apply {
                    pad(6, 14)
                    isSingleLine = true
                    ellipsize = TextUtils.TruncateAt.END
                    isFocusable = true
                    setOnClickListener { navigate("Chat", path, name) }
                })
                continue
            }
            val card=row().apply {
                pad(16,12)
                background=outlinedShape(surface,lineColor,18)
                isFocusable=true
                setOnClickListener {
                    if (projects) navigate("Chat",path,name)
                    else navigate("Report",report=item.getString("id"))
                }
            }
            val detail=if(projects) "Orchestrator" else item.getString("detail")
            card.addView(column().apply {
                addView(label(name,16,ink,true).apply { maxLines=2 })
                addView(label(detail,12,grey))
            },flex())
            card.addView(label("›",22,grey))
            feed.addView(card,LinearLayout.LayoutParams(-1,-2).apply {bottomMargin=dp(8)})
        }
    }

    private fun renderUsage(accounts: JSONObject) {
        status.text="Quota used  ·  5 hours and 7 days"
        val signature=accounts.toString()+"|"+(System.currentTimeMillis()/60000)
        if (last==signature) return
        last=signature
        usagePanel.removeAllViews()
        val compact=resources.configuration.screenHeightDp<570 || (usagePanel.height>0 && usagePanel.height<dp(380))
        for (name in listOf("AnthropicX","AnthropicY","OpenAI","Google","DeepSeek")) {
            val data=accounts.optJSONObject(name)
            val stamp=data?.optString("seen").orEmpty()
            val age=runCatching {
                val minutes=java.time.Duration.between(java.time.Instant.parse(stamp),java.time.Instant.now()).toMinutes()
                when { minutes<1 -> "Now"; minutes<60 -> "$minutes min ago"; minutes<1440 -> (minutes/60).toString()+" h ago"; else -> (minutes/1440).toString()+" d ago" }
            }.getOrDefault("")
            val state=when {
                data==null -> "Checking…"
                stamp.isEmpty() -> "Unavailable"
                data.optBoolean("stale") -> "Stale · $age"
                else -> age
            }
            val card=column().apply {
                background=outlinedShape(surface,lineColor,18)
                gravity=Gravity.CENTER_VERTICAL
                pad(14,0)
            }
            val header=row()
            header.addView(label("",16,ink,true).apply {
                text=SpannableString(name).apply {
                    if(name.startsWith("Anthropic")) {
                        setSpan(android.text.style.SubscriptSpan(),length-1,length,Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                        setSpan(android.text.style.RelativeSizeSpan(0.72f),length-1,length,Spanned.SPAN_EXCLUSIVE_EXCLUSIVE)
                    }
                }
                isSingleLine=true
                setAutoSizeTextTypeUniformWithConfiguration(10,16,1,android.util.TypedValue.COMPLEX_UNIT_SP)
            },flex())
            if (!compact) header.addView(label(state,11,grey))
            card.addView(header)
            val metrics=row()
            if(name=="DeepSeek") {
                metrics.addView(label(data?.optString("balance")?.takeIf {it.isNotEmpty()}?.let {"Balance  $it"} ?: "Balance  —",14,ink,true))
            } else {
                for ((key,period) in listOf("short" to "5h","week" to "7d")) {
                    val percent=if(data==null || data.isNull(key)) null else data.optInt(key)
                    metrics.addView(column().apply {
                        pad(4,0)
                        addView(label(period+"  "+(percent?.let {"$it%"} ?: "—"),13,ink,true))
                        if(!compact && percent!=null) addView(UiKit.progressBar(this@Orchestration,percent,R.color.slate))
                    },flex())
                }
            }
            if (compact) {
                header.addView(metrics,LinearLayout.LayoutParams(0,-2,1.4f))
                header.addView(label(state,10,grey))
            } else card.addView(metrics)
            usagePanel.addView(card,LinearLayout.LayoutParams(-1,0,1f).apply {bottomMargin=dp(if(compact) 2 else 8)})
        }
    }

    private fun fieldLabel(text: String) = label(text, 12, grey, true).apply { pad(4, 10) }

    private fun styledEdit(hintText: String, secret: Boolean = false) = EditText(this).apply {
        hint = hintText
        isSaveEnabled=false
        importantForAutofill=View.IMPORTANT_FOR_AUTOFILL_NO
        setTextColor(ink)
        setHintTextColor(grey)
        textSize = 14.5f
        background = outlinedShape(surface, lineColor, 14)
        pad(12, 10)
        maxLines = 1
        inputType = if (secret) InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD else InputType.TYPE_CLASS_TEXT
    }

    private fun settingsPage() {
        val dialog = Dialog(this, if (dark) android.R.style.Theme_Material_NoActionBar else android.R.style.Theme_Material_Light_NoActionBar)
        val page = column().apply { setBackgroundColor(paper); pad(20, 22) }
        page.addView(label("Configuration", 24, ink, true))
        settingsOpen = true
        dialog.setOnDismissListener { settingsOpen = false }

        fun section(text: String) {
            page.addView(label(text, 13, grey, true).apply { pad(4, 14) })
        }
        fun choose(options: List<String>, current: Int, select: (Int) -> Unit) {
            val list = row().apply { background = shape(panel, 24); pad(4, 4) }
            val buttons = mutableListOf<TextView>()
            fun update(which: Int) {
                buttons.forEachIndexed { i, v ->
                    v.isSelected = i == which
                    v.background = if (i == which) shape(surface, 20) else null
                    v.setTextColor(if (i == which) ink else grey)
                }
            }
            options.forEachIndexed { i, name ->
                val v = action(name) { update(i); select(i) }.apply { textSize = 13f; pad(4, 8) }
                buttons.add(v)
                list.addView(v, flex())
            }
            update(current)
            page.addView(list)
        }

        section("Appearance")
        choose(listOf("Default", "Default Dark"), if (dark) 1 else 0) {
            if ((it == 1) != dark) {
                draft.edit().putBoolean("dark", it == 1).apply()
                recreate()
            }
        }

        section("Connection")
        choose(listOf("USB", "Tailscale"), if (usb) 0 else 1) {
            if (pending) {
                Toast.makeText(this, "Wait for current action", Toast.LENGTH_SHORT).show()
                return@choose
            }
            generation++
            polling = false
            last = null
            lastJobs = ""
            status.text = "Connecting…"
            usb = it == 0
            checkLinks()
            draft.edit().putBoolean("usb", usb).apply()
            request("chat")
        }

        page.addView(label("Existing pairing stays saved. Enter both fields only to replace it.",13,grey).apply { pad(4,8) })
        page.addView(fieldLabel("Tailscale / Server URL"))
        val urlInput = styledEdit("")
        page.addView(urlInput)
        page.addView(fieldLabel("Bearer Token"))
        val tokInput = styledEdit("", secret = true)
        page.addView(tokInput)
        page.addView(action("Save pairing") {
            val newUrl = urlInput.text.toString().trim()
            val newTok = tokInput.text.toString().trim()
            val err = Prefs.validateSafeUrl(newUrl)
            if (err != null) {
                Toast.makeText(this, err, Toast.LENGTH_LONG).show()
                return@action
            }
            if (newTok.length < 16) {
                Toast.makeText(this, "Token looks too short", Toast.LENGTH_SHORT).show()
                return@action
            }
            prefs.baseUrl = newUrl
            prefs.token = newTok
            urlInput.text.clear()
            tokInput.text.clear()
            generation++
            polling = false
            last = null
            Toast.makeText(this, "Pairing saved", Toast.LENGTH_SHORT).show()
            request("chat")
        }.apply { background = shape(ink, 18); setTextColor(paper); pad(12, 10) }.also {
            val lp = LinearLayout.LayoutParams(-1, -2)
            lp.topMargin = dp(8)
            it.layoutParams = lp
        })

        if (this.page=="Chat") {
            val roleLabel = if (role == "Evaluator") "Evaluator" else "Orchestrator"
            section(roleLabel+" model")
            val models=listOf("auto","neon","sonnet")
            choose(listOf("Automatic","Neon","Sonnet"),models.indexOf(model)) {
                change { request("config",payload=JSONObject().put("choice",models[it])) }
            }
            page.addView(label(weekly+". Automatic uses Sonnet below 80%. Changing models clears context and keeps the transcript.",14,grey).apply {pad(5,10)})
            section("Effort")
            val levels=listOf("low","medium","high","xhigh")
            choose(listOf("Low","Medium","High","Extra High"),levels.indexOf(effort)) {
                change { request("effort",levels[it]) }
            }
            page.addView(label("Use \$plan to discuss a plan, \$dispatch to start work and \$reset to clear context. Tap + to paste a picture, then tap the preview to remove it.",14,grey).apply {pad(5,12)})
            page.addView(action("Reset context") { dialog.dismiss();confirmReset() })
        }
        section("Account usage")
        page.addView(action("Refresh both Anthropic accounts (uses Haiku tokens)") {
            change { request("usage",payload=JSONObject().put("refresh",true)) }
        })

        dialog.setContentView(ScrollView(this).apply {
            setBackgroundColor(paper)
            isFillViewport = true
            addView(page)
            setOnApplyWindowInsetsListener { v, i ->
                if (Build.VERSION.SDK_INT >= 30) {
                    val b = i.getInsets(WindowInsets.Type.systemBars() or WindowInsets.Type.ime())
                    v.setPadding(b.left, b.top, b.right, b.bottom)
                }
                i
            }
        })
        dialog.show()
    }

    // A settings change applies in place; the page stays open until Android's back.
    private fun change(apply: () -> Unit) {
        if (pending) Toast.makeText(this, "Wait for current action", Toast.LENGTH_SHORT).show() else apply()
    }

    private fun showJobs(items: JSONArray) {
        if (lastJobs == items.toString()) return
        lastJobs = items.toString()
        feed.removeAllViews()
        status.text = "Recent work   ·   ${items.length()} jobs"
        status.setTextColor(grey)
        if (items.length() == 0) feed.addView(label("No delegated work yet.", 16, grey))
        for (index in 0 until items.length()) {
            val job = items.getJSONObject(index)
            val id = job.optInt("id")
            val state = job.optString("state")
            val card = column().apply { pad(15, 13); background = outlinedShape(panel, lineColor, 18) }
            val prov = job.optString("provider").ifBlank { job.optString("mode") }
            val mdl = job.optString("model")
            val eff = job.optString("effort")
            val ctx = job.optString("context_window")
            val combo = listOf(prov.uppercase(), mdl, eff, ctx).filter { it.isNotBlank() }.joinToString(" · ")
            card.addView(label("#$id   $combo   ·   $state", 12, ink, true))
            val meta = mutableListOf<String>()
            val cwd = job.optString("cwd")
            if (cwd.isNotBlank()) meta.add(cwd.replace('\\', '/').substringAfterLast('/'))
            val acct = job.optString("account")
            if (prov == "claude" && acct.isNotBlank()) meta.add("acct:$acct")
            val tid = job.optInt("thread_id", -1)
            if (tid > 0) meta.add("thread:#$tid")
            if (job.optInt("auto_compact") == 1) meta.add("auto-compact")
            if (meta.isNotEmpty()) card.addView(label(meta.joinToString("  ·  "), 11, grey).apply { pad(0, 2) })
            card.addView(label(job.optString("brief"), 14).apply { pad(0, 6) })

            val details = listOf("note", "result", "review", "error").mapNotNull { field ->
                job.optString(field).takeIf { it.isNotBlank() }?.let { field.uppercase() + "\n" + it }
            }.joinToString("\n\n")

            val controls = row()
            if (details.isNotBlank()) {
                val body = label(details, 13).apply { visibility = View.GONE; setTextIsSelectable(true); pad(0, 6) }
                val toggle = label("Show report  ↓", 13, ink, true).apply { pad(0, 8) }
                toggle.setOnClickListener {
                    body.visibility = if (body.visibility == View.GONE) View.VISIBLE else View.GONE
                    toggle.text = if (body.visibility == View.GONE) "Show report  ↓" else "Hide report  ↑"
                }
                controls.addView(toggle, flex())
                card.addView(controls)
                card.addView(body)
            } else {
                controls.addView(View(this), flex())
                card.addView(controls)
            }
            if (state in terminalStates) {
                controls.addView(label("Delete", 12, grey, true).apply {
                    pad(12, 6)
                    background = outlinedShape(surface, lineColor, 14)
                    setOnClickListener {
                        request("job/delete", payload = JSONObject().put("id", id))
                    }
                })
            } else {
                controls.addView(label("Cancel", 12, ink, true).apply {
                    pad(12, 6)
                    background = outlinedShape(surface, ink, 14)
                    setOnClickListener {
                        request("job/cancel", payload = JSONObject().put("id", id))
                    }
                })
            }
            feed.addView(card, LinearLayout.LayoutParams(-1, -2).apply { bottomMargin = dp(12) })
        }
    }

    private fun picture(file: String, caption: String) {
        val target = role
        val scope=project
        val view = ImageView(this).apply {
            adjustViewBounds = true
            contentDescription = caption
            scaleType = ImageView.ScaleType.FIT_CENTER
        }
        val title = label(caption.ifBlank { "Picture" }, 13, grey).apply { pad(0, 8) }
        feed.addView(view, -1, -2)
        feed.addView(title)
        photos.execute {
            val image = runCatching {
                val data = fetch("picture", file, target,extra=JSONObject().put("project",scope)).getOrThrow().getString("image")
                val bytes = Base64.decode(data, 0)
                BitmapFactory.decodeByteArray(bytes, 0, bytes.size)
            }.getOrNull()
            runOnUiThread {
                if (isDestroyed || view.parent == null) return@runOnUiThread
                if (image == null) {
                    title.text = "Picture unavailable"
                    return@runOnUiThread
                }
                val follow = feed.height - scroll.height - scroll.scrollY < dp(80)
                view.setImageBitmap(image)
                if (follow) bottom()
                view.setOnClickListener { zoom(image) }
            }
        }
    }

    private fun zoom(image: android.graphics.Bitmap) {
        val dialog = Dialog(this, android.R.style.Theme_Black_NoTitleBar_Fullscreen)
        dialog.setContentView(ImageView(this).apply {
            setImageBitmap(image)
            setOnClickListener { dialog.dismiss() }
        })
        dialog.show()
    }

    private val mdImage = Regex("""!\[([^\]]*)]\(\s*<?([^)\s>]+)>?(?:\s+"[^"]*")?\s*\)""")
    private val fence = Regex("""^\s{0,3}```""")

    // Markdown text with its pictures (![alt](path)) drawn in place, under the given column.
    private fun markdown(parent: LinearLayout, raw: String, size: Int) {
        val text = StringBuilder()
        var inFence = false
        var shown = 0
        fun flush() {
            val chunk = text.toString().trim('\n')
            text.setLength(0)
            if (chunk.isBlank()) return
            parent.addView(label("", size).apply {
                this.text = MarkdownText.render(this@Orchestration, chunk)
                setTextIsSelectable(true)
                setPadding(0, dp(5), 0, 0)
            })
        }
        for (line in raw.replace("\r\n", "\n").split('\n')) {
            if (fence.containsMatchIn(line)) inFence = !inFence
            if (inFence || !mdImage.containsMatchIn(line)) { text.append(line).append('\n'); continue }
            var at = 0
            for (m in mdImage.findAll(line)) {
                text.append(line, at, m.range.first)
                at = m.range.last + 1
                if (shown++ >= 12) { text.append(m.groupValues[1]); continue }
                flush()
                markdownImage(parent, m.groupValues[2], m.groupValues[1])
            }
            text.append(line.substring(at)).append('\n')
        }
        flush()
    }

    private fun markdownImage(parent: LinearLayout, ref: String, alt: String) {
        val scope = project
        val report = reportId
        val target = role
        val key = "$scope|$report|$ref"
        val view = ImageView(this).apply {
            adjustViewBounds = true
            contentDescription = alt.ifBlank { "Picture" }
            scaleType = ImageView.ScaleType.FIT_CENTER
        }
        parent.addView(view, LinearLayout.LayoutParams(-1, -2).apply { topMargin = dp(8) })
        val caption = label(alt.ifBlank { ref.substringAfterLast('/').substringAfterLast('\\') }, 12, grey).apply { pad(0, 4) }
        parent.addView(caption)
        fun show(image: android.graphics.Bitmap) {
            view.setImageBitmap(image)
            view.setOnClickListener { zoom(image) }
            if (alt.isBlank()) caption.visibility = View.GONE
        }
        images.get(key)?.let { show(it); return }
        photos.execute {
            val image = runCatching {
                val bytes = when {
                    ref.startsWith("data:image/") -> Base64.decode(ref.substringAfter("base64,"), 0)
                    ref.startsWith("https://") || ref.startsWith("http://") -> {
                        val conn = URL(ref).openConnection() as HttpURLConnection
                        try {
                            conn.connectTimeout = 5000; conn.readTimeout = 10000
                            conn.inputStream.use { it.readBytes() }
                        } finally { conn.disconnect() }
                    }
                    else -> Base64.decode(fetch("image", ref, target,
                        extra = JSONObject().put("project", scope).put("report", report)).getOrThrow().getString("image"), 0)
                }
                BitmapFactory.decodeByteArray(bytes, 0, bytes.size)!!
            }.getOrNull()
            runOnUiThread {
                if (isDestroyed || view.parent == null) return@runOnUiThread
                if (image == null) { caption.text = "Picture unavailable: " + ref.substringAfterLast('/'); return@runOnUiThread }
                images.put(key, image)
                val follow = page == "Chat" && feed.height - scroll.height - scroll.scrollY < dp(80)
                show(image)
                if (follow) bottom()
            }
        }
    }

    private fun fetch(
        path: String,
        msg: String,
        target: String,
        cable: Boolean = usb,
        extra: JSONObject? = null,
    ): Result<JSONObject> {
        val base = if (cable) "http://127.0.0.1" else prefs.baseUrl
        val token = prefs.token
        return runCatching {
            check(token.isNotEmpty()) { "Pair in Configuration" }
            check(Prefs.validateSafeUrl(base) == null) { "Connect USB to learn the PC address" }
            val host = URL(base).host
            require(if (cable) host == "127.0.0.1" else Prefs.isTailscaleIpv4(host) || host.endsWith(".ts.net"))
            val conn = URL("http", host, 8766, "/$path").openConnection(Proxy.NO_PROXY) as HttpURLConnection
            try {
                conn.instanceFollowRedirects = false
                conn.connectTimeout = if (cable) 1500 else 3500
                conn.readTimeout = when (path) {
                    "reset", "usage", "models" -> 25000
                    "chat", "jobs" -> 6000
                    else -> 18000
                }
                conn.setRequestProperty("Connection", "close")
                conn.requestMethod = "POST"
                conn.doOutput = true
                conn.setRequestProperty("Authorization", "Bearer $token")
                val body = JSONObject().put("message", msg).put("role", target).put("effort", if(path=="effort") msg else "")
                if (extra != null) {
                    val keys = extra.keys()
                    while (keys.hasNext()) {
                        val k = keys.next()
                        body.put(k, extra.get(k))
                    }
                }
                val bytes = body.toString().toByteArray()
                conn.setFixedLengthStreamingMode(bytes.size)
                conn.outputStream.use { it.write(bytes) }
                val stream = if (conn.responseCode in 200..299) conn.inputStream else conn.errorStream
                val text = stream?.bufferedReader()?.use { it.readText() } ?: "{}"
                val json = JSONObject(text)
                if (conn.responseCode==401) error("Pairing expired • Check Configuration")
                if (conn.responseCode !in 200..299) {
                    throw IllegalStateException(json.optString("error", "HTTP ${conn.responseCode}"))
                }
                json
            } finally {
                conn.disconnect()
            }
        }
    }

    private fun showMessages(items:org.json.JSONArray) {
        val signature=items.toString()
        if(signature==last) return
        val follow=last==null || feed.height-scroll.height-scroll.scrollY<dp(80)
        last=signature
        feed.removeAllViews()
        for(index in 0 until items.length()) {
            val item=items.getJSONObject(index)
            val kind=item.optString("kind")
            val text=item.optString("body")
            val mine=kind=="user"
            val modelName=item.optString("model").replaceFirstChar {it.uppercase()}
            if(kind=="legacy") continue
            if(kind=="divider") {
                feed.addView(View(this).apply { setBackgroundColor(lineColor) },
                    LinearLayout.LayoutParams(-1,dp(1)).apply { setMargins(dp(4),dp(6),dp(4),dp(22)) })
                continue
            }
            if(kind=="notice" || kind=="error" || kind=="pending") {
                feed.addView(label(if(kind=="pending") modelName+" is thinking…" else text,13,grey).apply {
                    pad(4,14);gravity=Gravity.CENTER
                },LinearLayout.LayoutParams(-1,-2).apply {bottomMargin=dp(16)})
                continue
            }
            val fold=mine && text.startsWith("[Workstation receipt #")
            val card=column()
            if(mine && !fold) {card.background=shape(tint);card.pad(14,11)}
            val title=label(when { fold -> text.substringBefore("]")+"]  ▾";mine -> "You";else -> modelName },13,ink,true)
            card.addView(title)
            if(kind=="assistant") {
                if(text.isNotBlank()) markdown(card,text,16)
                feed.addView(card,LinearLayout.LayoutParams(-1,-2).apply {bottomMargin=dp(16)})
                if(item.optInt("image")==1) picture(item.getInt("id").toString(),"Attachment")
                continue
            }
            val content=label("",16).apply {
                this.text=text
                setTextIsSelectable(true);setPadding(0,dp(5),0,0)
            }
            if(fold) {
                content.visibility=View.GONE
                title.pad(0,10)
                title.setOnClickListener { content.visibility=if(content.visibility==View.GONE) View.VISIBLE else View.GONE }
            }
            if(text.isNotBlank()) card.addView(content)
            feed.addView(card,LinearLayout.LayoutParams(-1,-2).apply {
                bottomMargin=dp(16);if(mine && !fold) leftMargin=dp(26)
            })
            if(item.optInt("image")==1) picture(item.getInt("id").toString(),"Attachment")
        }
        if(follow) bottom()
    }

    private fun showChat(raw: String) {
        if (raw == last) return
        val follow = last == null || feed.height - scroll.height - scroll.scrollY < dp(80)
        last = raw
        feed.removeAllViews()
        var kind = ""
        val body = mutableListOf<String>()
        fun flush() {
            val text = body.joinToString("\n").trim()
            body.clear()
            if (text.isBlank()) return
            val mine = kind == "You"
            val tool = kind == "Activity"
            val card = column()
            if (mine || tool) {
                card.background = shape(if (mine) tint else panel)
                card.pad(14, 11)
            }
            val titleText = if (tool) "▸  " + text.lineSequence().first().take(56) else kind
            val title = label(titleText, 12, if (tool) grey else ink, true)
            card.addView(title)
            val content = label("", if (tool) 13 else 15.5f.toInt()).apply {
                this.text = when {
                    kind == "Claude" -> MarkdownText.render(this@Orchestration, text)
                    mine -> formatCommandText(text)
                    else -> text
                }
                setTextIsSelectable(true)
                setPadding(0, dp(5), 0, 0)
            }
            if (tool) {
                content.visibility = View.GONE
                title.setOnClickListener {
                    content.visibility = if (content.visibility == View.GONE) View.VISIBLE else View.GONE
                    title.text = if (content.visibility == View.VISIBLE) "▾  Hide activity" else "▸  " + text.lineSequence().first().take(56)
                }
            }
            card.addView(content)
            feed.addView(card, LinearLayout.LayoutParams(-1, -2).apply {
                bottomMargin = dp(16)
                if (mine) leftMargin = dp(26)
            })
        }
        var count = 0
        for (line in raw.lines()) {
            if (line.contains("ember-gallery ")) {
                val images = runCatching { JSONObject(line.substringAfter("ember-gallery ")).getJSONArray("images") }.getOrNull()
                if (images != null) {
                    flush()
                    kind = ""
                    for (i in 0 until images.length()) {
                        val item = images.optJSONObject(i) ?: continue
                        if (count++ < 12) picture(item.optString("file"), item.optString("caption").ifBlank { item.optString("name") })
                    }
                    continue
                }
            }
            if (line.contains("[Pasted picture saved at ")) {
                flush()
                kind = ""
                val file = line.substringAfter("[Pasted picture saved at ").substringBefore("]").replace('\\', '/').substringAfterLast('/')
                if (count++ < 12) picture(file, "Attachment")
                continue
            }
            val next = when {
                line.startsWith("> ") -> "You"
                line.startsWith("● ") || line.startsWith("  ⎿") || line.startsWith("· ") -> "Activity"
                line.startsWith("! ") -> "Error"
                line.startsWith("  ") && kind.isNotEmpty() -> kind
                else -> "Claude"
            }
            if (next != kind || line.startsWith("> ")) flush()
            kind = next
            body.add(if (kind == "You") line.drop(2) else line)
        }
        flush()
        if (follow) bottom()
    }
}
