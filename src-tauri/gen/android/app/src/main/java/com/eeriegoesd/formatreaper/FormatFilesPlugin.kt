package com.eeriegoesd.formatreaper

import android.app.Activity
import android.content.ContentValues
import android.content.Intent
import android.net.Uri
import android.os.Environment
import android.provider.MediaStore
import android.provider.OpenableColumns
import android.webkit.MimeTypeMap
import androidx.activity.result.ActivityResult
import app.tauri.annotation.ActivityCallback
import app.tauri.annotation.Command
import app.tauri.annotation.InvokeArg
import app.tauri.annotation.TauriPlugin
import app.tauri.plugin.Invoke
import app.tauri.plugin.JSArray
import app.tauri.plugin.JSObject
import app.tauri.plugin.Plugin
import java.io.File

// The files the user picks, and the converted files the app hands back.
//
// Android gives an app only what the user picks in the phone's own picker, as
// content:// addresses that FFmpeg cannot open. So each picked file is copied
// into the app's cache first and FFmpeg works on the copy. A finished file is
// copied into the phone's Download/Format Reaper folder, where the Files app
// and every other app can see it. Rust asks this plugin
// (src/android_files.rs); the page never calls it.

@InvokeArg
class ExportArgs {
  lateinit var path: String
  lateinit var name: String
}

@InvokeArg
class ViewArgs {
  lateinit var uri: String
}

@TauriPlugin
class FormatFilesPlugin(private val activity: Activity) : Plugin(activity) {

  // The phone's own picker, several files at once, videos, audio and images.
  // Backing out of it answers with an empty list.
  @Command
  fun pickFiles(invoke: Invoke) {
    val intent = Intent(Intent.ACTION_OPEN_DOCUMENT)
    intent.addCategory(Intent.CATEGORY_OPENABLE)
    intent.type = "*/*"
    intent.putExtra(Intent.EXTRA_MIME_TYPES, arrayOf("video/*", "audio/*", "image/*"))
    intent.putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true)
    startActivityForResult(invoke, intent, "filesPicked")
  }

  @ActivityCallback
  fun filesPicked(invoke: Invoke, result: ActivityResult) {
    val uris = mutableListOf<Uri>()
    val data = result.data
    if (result.resultCode == Activity.RESULT_OK && data != null) {
      val clip = data.clipData
      if (clip != null) {
        for (i in 0 until clip.itemCount) uris.add(clip.getItemAt(i).uri)
      } else {
        data.data?.let { uris.add(it) }
      }
    }
    // Copying a big video takes a moment: off the main thread.
    Thread {
      try {
        val files = JSArray()
        for (uri in uris) {
          val name = displayName(uri)
          // One folder per file, so two files with the same name never meet.
          val dir = File(activity.cacheDir, "picked/" + System.nanoTime())
          dir.mkdirs()
          val dest = File(dir, name)
          activity.contentResolver.openInputStream(uri)?.use { input ->
            dest.outputStream().use { output -> input.copyTo(output, 1 shl 20) }
          } ?: continue
          val f = JSObject()
          f.put("path", dest.absolutePath)
          f.put("name", name)
          files.put(f)
        }
        val out = JSObject()
        out.put("files", files)
        invoke.resolve(out)
      } catch (e: Exception) {
        invoke.reject(e.message ?: "The file could not be read.")
      }
    }.start()
  }

  private fun displayName(uri: Uri): String {
    activity.contentResolver
      .query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
      ?.use { c ->
        if (c.moveToFirst() && !c.isNull(0)) {
          // Never a path: a name with a slash in it would leave the folder.
          return c.getString(0).replace('/', '_')
        }
      }
    return "file"
  }

  // Copies a converted file into Download/Format Reaper. Android adds " (1)"
  // and so on when the name is taken. Answers with the file's address there
  // and the name it ended up with.
  @Command
  fun exportFile(invoke: Invoke) {
    val args = invoke.parseArgs(ExportArgs::class.java)
    Thread {
      try {
        val src = File(args.path)
        val ext = args.name.substringAfterLast('.', "").lowercase()
        val mime = MimeTypeMap.getSingleton().getMimeTypeFromExtension(ext) ?: "application/octet-stream"
        val values = ContentValues()
        values.put(MediaStore.MediaColumns.DISPLAY_NAME, args.name)
        values.put(MediaStore.MediaColumns.MIME_TYPE, mime)
        values.put(MediaStore.MediaColumns.RELATIVE_PATH, Environment.DIRECTORY_DOWNLOADS + "/Format Reaper")
        values.put(MediaStore.MediaColumns.IS_PENDING, 1)
        val resolver = activity.contentResolver
        val uri = resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
          ?: throw Exception("The Download folder could not be written to.")
        try {
          resolver.openOutputStream(uri)?.use { out ->
            src.inputStream().use { it.copyTo(out, 1 shl 20) }
          } ?: throw Exception("The Download folder could not be written to.")
        } catch (e: Exception) {
          resolver.delete(uri, null, null)
          throw e
        }
        val done = ContentValues()
        done.put(MediaStore.MediaColumns.IS_PENDING, 0)
        resolver.update(uri, done, null, null)
        var finalName = args.name
        resolver.query(uri, arrayOf(MediaStore.MediaColumns.DISPLAY_NAME), null, null, null)?.use { c ->
          if (c.moveToFirst() && !c.isNull(0)) finalName = c.getString(0)
        }
        val out = JSObject()
        out.put("uri", uri.toString())
        out.put("name", finalName)
        out.put("mime", mime)
        invoke.resolve(out)
      } catch (e: Exception) {
        invoke.reject(e.message ?: "The file could not be saved.")
      }
    }.start()
  }

  // Opens a saved file in whatever app the phone uses for that kind of file.
  @Command
  fun viewFile(invoke: Invoke) {
    val args = invoke.parseArgs(ViewArgs::class.java)
    try {
      val uri = Uri.parse(args.uri)
      val intent = Intent(Intent.ACTION_VIEW)
      intent.setDataAndType(uri, activity.contentResolver.getType(uri))
      intent.addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_ACTIVITY_NEW_TASK)
      activity.startActivity(Intent.createChooser(intent, null))
      invoke.resolve()
    } catch (e: Exception) {
      invoke.reject("No app on this phone opens that kind of file.")
    }
  }
}
