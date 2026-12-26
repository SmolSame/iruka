package com.streamtube.app.ui.components

import android.content.ClipData
import android.content.ClipboardManager
import android.content.Context
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.background
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.rememberModalBottomSheetState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.ImeAction
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.streamtube.app.data.prefs.K
import com.streamtube.app.data.together.RoomPerson
import com.streamtube.app.data.together.RoomStage
import com.streamtube.app.data.together.Together
import com.streamtube.app.data.together.TogetherState
import com.streamtube.app.data.together.roomCode
import com.streamtube.app.data.together.spacedCode
import com.streamtube.app.i18n.tr
import com.streamtube.app.ui.LocalActions
import com.streamtube.app.ui.LocalContainer
import com.streamtube.app.ui.LocalSettings
import com.streamtube.app.ui.icons.Lucide
import com.streamtube.app.ui.look.Iruka
import kotlinx.coroutines.launch

/** A room to watch together in (the desktop's `src/ui/app/together.rs`). */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun RoomSheet(onDismiss: () -> Unit) {
    val c = LocalContainer.current
    val state by c.together.state.collectAsState()
    ModalBottomSheet(onDismissRequest = onDismiss, sheetState = rememberModalBottomSheetState(skipPartiallyExpanded = true)) {
        Column(
            Modifier.weight(1f, fill = false).verticalScroll(rememberScrollState()).imePadding().padding(horizontal = 20.dp).padding(top = 4.dp, bottom = 18.dp),
            verticalArrangement = Arrangement.spacedBy(14.dp),
        ) {
            Text(tr("Watch together"), style = MaterialTheme.typography.titleLarge, fontWeight = FontWeight.Bold)
            when (state.stage) {
                RoomStage.Out -> NoRoom(c.together)
                RoomStage.Opening -> Waits(tr("Opening a room…"), c.together)
                RoomStage.Knocking -> Waits(tr("Waiting for the host to let you in…"), c.together)
                RoomStage.In -> InRoom(state, c.together)
            }
        }
    }
}

@Composable
private fun ColumnScope.Waits(text: String, together: Together) {
    Text(text, Modifier.fillMaxWidth().padding(vertical = 18.dp), style = MaterialTheme.typography.bodyMedium, color = Iruka.pal.text2, textAlign = TextAlign.Center)
    FilledTonalButton(onClick = { together.leave() }, modifier = Modifier.fillMaxWidth()) { Text(tr("Cancel")) }
}

@Composable
private fun ColumnScope.NoRoom(together: Together) {
    val c = LocalContainer.current
    val actions = LocalActions.current
    val p = Iruka.pal
    val kept = LocalSettings.current.roomName
    var name by remember { mutableStateOf(kept) }
    var code by remember { mutableStateOf("") }
    // the name goes out with the room, so it is kept first
    fun named(then: () -> Unit) { c.scope.launch { if (name.trim() != kept) c.settings.set(K.roomName, name.trim()); then() } }
    val join = {
        when (val six = roomCode(code)) {
            null -> actions.toast(tr("A code has 6 digits"))
            else -> named { together.enter(six) }
        }
    }
    Text(tr("Everybody plays the video on their own device. Iruka keeps them at the same second"), style = MaterialTheme.typography.bodyMedium, color = p.text2)
    OutlinedTextField(name, { if (it.length <= 32) name = it }, Modifier.fillMaxWidth(), singleLine = true, label = { Text(tr("Your name")) })
    Button(onClick = { named { together.open() } }, modifier = Modifier.fillMaxWidth()) {
        Icon(Lucide.UsersRound, null, Modifier.size(18.dp)); Spacer(Modifier.width(8.dp)); Text(tr("Open a room"))
    }
    Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(10.dp)) {
        OutlinedTextField(
            code, { if (it.length <= 9) code = it }, Modifier.weight(1f), singleLine = true, placeholder = { Text("000 000") },
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number, imeAction = ImeAction.Go), keyboardActions = KeyboardActions(onGo = { join() }),
        )
        FilledTonalButton(onClick = join) { Text(tr("Join")) }
    }
    Text(
        tr("People in a room connect to each other directly and can see each other's IP address, so share the code only with friends"),
        style = MaterialTheme.typography.bodySmall, color = p.text3,
    )
}

@Composable
private fun ColumnScope.InRoom(state: TogetherState, together: Together) {
    val actions = LocalActions.current
    val context = LocalContext.current
    val p = Iruka.pal
    Row(
        Modifier.fillMaxWidth().pressable(onClick = {
            (context.getSystemService(Context.CLIPBOARD_SERVICE) as ClipboardManager).setPrimaryClip(ClipData.newPlainText("Iruka", state.code))
            actions.toast(tr("Code copied"))
        }, corner = 16.dp).padding(vertical = 14.dp),
        horizontalArrangement = Arrangement.Center, verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(spacedCode(state.code), fontSize = 34.sp, fontWeight = FontWeight.Bold, color = p.text)
        Spacer(Modifier.width(14.dp))
        Icon(Lucide.Copy, tr("Copy"), Modifier.size(20.dp), tint = p.text2)
    }
    if (state.lost) Text(tr("Lost the room, looking for it…"), style = MaterialTheme.typography.bodyMedium, color = p.text2)
    if (state.away) Row(verticalAlignment = Alignment.CenterVertically) {
        Text(tr("You are watching something else"), Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium, color = p.text2)
        FilledTonalButton(onClick = { together.comeBack() }) { Text(tr("Back to the room")) }
    }
    for (guest in state.waiting) Row(verticalAlignment = Alignment.CenterVertically) {
        Text(tr("{0} wants to watch with you", guest.name), Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
        Button(onClick = { together.admit(guest.id) }) { Text(tr("Let in")) }
        IconButton(onClick = { together.refuse(guest.id) }) { Icon(Lucide.X, tr("Refuse")) }
    }
    Column { for (who in state.room.people) PersonRow(who, state, together) }
    if (state.hosting) Row(
        Modifier.fillMaxWidth().pressable(onClick = { together.setEveryone(!state.room.everyone) }, sink = 0.985f), verticalAlignment = Alignment.CenterVertically,
    ) {
        Text(tr("Everybody may pause, seek and change the video"), Modifier.weight(1f), style = MaterialTheme.typography.bodyMedium)
        Spacer(Modifier.width(12.dp))
        Switch(state.room.everyone, { together.setEveryone(it) })
    } else if (!state.room.everyone) {
        Text(tr("Only the host moves the film in this room"), style = MaterialTheme.typography.bodyMedium, color = p.text2)
    }
    FilledTonalButton(onClick = { together.leave() }, modifier = Modifier.fillMaxWidth()) { Text(if (state.hosting) tr("Close the room") else tr("Leave the room")) }
}

@Composable
private fun PersonRow(who: RoomPerson, state: TogetherState, together: Together) {
    val p = Iruka.pal
    val me = who.id == state.me
    Row(Modifier.fillMaxWidth().heightIn(min = 44.dp), verticalAlignment = Alignment.CenterVertically) {
        Box(Modifier.size(28.dp).background(p.accent.copy(alpha = 0.22f), CircleShape), contentAlignment = Alignment.Center) {
            Text(who.name.trim().take(1).uppercase(), style = MaterialTheme.typography.labelMedium, color = p.text)
        }
        Spacer(Modifier.width(12.dp))
        Row(Modifier.weight(1f), verticalAlignment = Alignment.CenterVertically) {
            Text(who.name, Modifier.weight(1f, fill = false), style = MaterialTheme.typography.bodyMedium, maxLines = 1, overflow = TextOverflow.Ellipsis)
            Text(
                when { me -> tr("you"); who.id == Together.HOST -> tr("host"); else -> "" },
                Modifier.padding(start = 8.dp), style = MaterialTheme.typography.bodySmall, color = p.text3, maxLines = 1,
            )
        }
        // whose player the others keep to
        if (who.id == state.room.leader) Icon(Lucide.Play, null, Modifier.size(16.dp), tint = p.accent)
        if (state.hosting && !me) IconButton(onClick = { together.refuse(who.id) }) { Icon(Lucide.X, tr("Remove from the room")) }
    }
}
