// SPDX-License-Identifier: MIT OR Apache-2.0
package org.radiopost.radio

import android.app.Notification
import android.app.NotificationChannel
import android.app.NotificationManager
import android.app.PendingIntent
import android.app.Service
import android.content.Context
import android.content.Intent
import android.content.pm.ServiceInfo
import android.os.IBinder
import android.os.PowerManager
import org.radiopost.mail.MailActivity

/**
 * Keeps the station running while the screen is off: Android stops a background app's
 * microphone, so the radio's audio needs a foreground service and its notification.
 */
class RadioService : Service() {
    private var wake: PowerManager.WakeLock? = null

    override fun onBind(intent: Intent?): IBinder? = null

    override fun onStartCommand(intent: Intent?, flags: Int, startId: Int): Int {
        val manager = getSystemService(NotificationManager::class.java)
        manager.createNotificationChannel(
            NotificationChannel(CHANNEL, "Radio", NotificationManager.IMPORTANCE_LOW),
        )
        val open = PendingIntent.getActivity(
            this, 0, Intent(this, MailActivity::class.java), PendingIntent.FLAG_IMMUTABLE,
        )
        val note = Notification.Builder(this, CHANNEL)
            .setContentTitle("RadioPost radio on")
            .setContentText("Aether FM is listening on the radio")
            .setSmallIcon(android.R.drawable.stat_sys_data_bluetooth)
            .setContentIntent(open)
            .setOngoing(true)
            .build()
        startForeground(1, note, ServiceInfo.FOREGROUND_SERVICE_TYPE_MICROPHONE)
        if (wake == null) {
            wake = getSystemService(PowerManager::class.java)
                .newWakeLock(PowerManager.PARTIAL_WAKE_LOCK, "radiopost:radio")
                .also { it.acquire() }
        }
        AprsBeacons.start(this)
        return START_NOT_STICKY
    }

    override fun onDestroy() {
        if (BluetoothTnc.connected == null) AprsBeacons.stop()
        Station.stop()
        wake?.let { if (it.isHeld) it.release() }
        wake = null
        super.onDestroy()
    }

    companion object {
        private const val CHANNEL = "radio"

        fun start(context: Context) {
            context.startForegroundService(Intent(context, RadioService::class.java))
        }

        fun stop(context: Context) {
            context.stopService(Intent(context, RadioService::class.java))
        }
    }
}
