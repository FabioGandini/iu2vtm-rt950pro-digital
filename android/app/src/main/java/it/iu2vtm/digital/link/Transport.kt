package it.iu2vtm.digital.link

import kotlinx.coroutines.channels.Channel

/** Bytes to and from the radio. [incoming] closes when the connection is lost. */
interface Transport {
    val incoming: Channel<ByteArray>
    suspend fun open()
    suspend fun write(b: ByteArray)
    fun close()
}

/** The connection couldn't be made, or was lost. [kind] picks the words the person reads. */
class LinkError(val kind: Kind, detail: String = kind.name) : Exception(detail) {
    enum class Kind { NO_BLUETOOTH, NOT_FOUND, LOST, NO_ANSWER, WRONG_DEVICE, PIN_NEEDED, PIN_WRONG, PIN_WAIT, OLD_FIRMWARE }
}
