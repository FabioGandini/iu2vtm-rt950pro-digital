package it.iu2vtm.digital.radio

import android.content.Context
import it.iu2vtm.digital.link.BleTransport
import it.iu2vtm.digital.link.Transport

const val SIMULATOR = ""

fun transportFor(c: Context, address: String): Transport = BleTransport(c, address)
