package com.lumevo.labelstudio.ui

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import com.lumevo.labelstudio.R

/** "LL Studio 0.9.0 is available": on the home screen when an update is waiting. */
@Composable
fun UpdateBanner(s: AppState) {
    LaunchedEffect(Unit) { s.updater.check() }
    val u = s.updater.available ?: return
    Column(
        Modifier.padding(horizontal = 12.dp, vertical = 4.dp).fillMaxWidth().clip(RoundedCornerShape(12.dp))
            .background(pal.accent.copy(alpha = 0.10f)).padding(horizontal = 14.dp, vertical = 10.dp),
    ) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Ic(R.drawable.ic_download, null, tint = pal.accent)
            Spacer(Modifier.width(10.dp))
            Column(Modifier.weight(1f)) {
                Text("LL Studio ${u.version} is available", color = pal.text, style = MaterialTheme.typography.bodyMedium, fontWeight = FontWeight.SemiBold)
                if (u.notes.isNotBlank()) Text(u.notes.trim().lines().first(), color = pal.muted, style = MaterialTheme.typography.bodySmall)
            }
        }
        if (s.updater.downloading) {
            Spacer(Modifier.height(8.dp))
            LinearProgressIndicator(progress = { s.updater.progress }, modifier = Modifier.fillMaxWidth())
        } else {
            Row(Modifier.fillMaxWidth(), horizontalArrangement = androidx.compose.foundation.layout.Arrangement.End) {
                TextButton({ s.updater.later() }) { Text("Later") }
                Button({ s.updater.install() }) { Text("Update") }
            }
        }
    }
}
