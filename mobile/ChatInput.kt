package dev.antigravity.remote

import android.content.ClipboardManager
import android.content.Context
import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import android.util.Base64
import android.view.inputmethod.*
import android.widget.EditText
import java.io.ByteArrayOutputStream

/** Read only the image the user pasted. Gboard grants access until decoding completes. */
class ChatInput(ctx:Context, val attach:(Uri,()->Unit)->Unit):EditText(ctx) {
    fun pastePicture():Boolean {
        val clip=context.getSystemService(ClipboardManager::class.java).primaryClip ?: return false
        for(i in 0 until clip.itemCount) {
            val uri=clip.getItemAt(i).uri ?: continue
            if(uri.scheme=="content" && (clip.description.hasMimeType("image/*") ||
                        runCatching { context.contentResolver.getType(uri)?.startsWith("image/") }.getOrNull()==true)) {
                attach(uri){}
                return true
            }
        }
        return false
    }
    override fun onTextContextMenuItem(id:Int):Boolean {
        if(id==android.R.id.paste && pastePicture()) return true
        return super.onTextContextMenuItem(id)
    }
    override fun onCreateInputConnection(attrs:EditorInfo):InputConnection? {
        val base=super.onCreateInputConnection(attrs) ?: return null
        attrs.contentMimeTypes=arrayOf("image/*")
        return object:InputConnectionWrapper(base,false) {
            override fun commitContent(info:InputContentInfo, flags:Int, opts:android.os.Bundle?):Boolean {
                if(!info.description.hasMimeType("image/*")) return false
                val grant=flags and InputConnection.INPUT_CONTENT_GRANT_READ_URI_PERMISSION!=0
                if(grant && runCatching { info.requestPermission() }.isFailure) return false
                attach(info.contentUri){if(grant) info.releasePermission()}
                return true
            }
        }
    }

    fun decode(uri:Uri):Pair<Bitmap,String> {
        val source=android.graphics.ImageDecoder.createSource(context.contentResolver,uri)
        val bmp=android.graphics.ImageDecoder.decodeBitmap(source){decoder,info,_ ->
            decoder.allocator=android.graphics.ImageDecoder.ALLOCATOR_SOFTWARE
            val size=info.size
            val factor=minOf(1f,1920f/maxOf(size.width,size.height))
            decoder.setTargetSize((size.width*factor).toInt().coerceAtLeast(1),(size.height*factor).toInt().coerceAtLeast(1))
        }
        val out=ByteArrayOutputStream()
        check(bmp.compress(Bitmap.CompressFormat.JPEG,90,out))
        return bmp to Base64.encodeToString(out.toByteArray(),Base64.NO_WRAP)
    }
}
