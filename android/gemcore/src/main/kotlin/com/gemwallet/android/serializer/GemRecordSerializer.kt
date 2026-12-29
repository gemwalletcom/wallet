package com.gemwallet.android.serializer

import kotlinx.serialization.KSerializer
import kotlinx.serialization.descriptors.PrimitiveKind
import kotlinx.serialization.descriptors.PrimitiveSerialDescriptor
import kotlinx.serialization.descriptors.SerialDescriptor
import kotlinx.serialization.encoding.Decoder
import kotlinx.serialization.encoding.Encoder
import kotlinx.serialization.modules.SerializersModule
import uniffi.gemstone.GemAmountRequest
import uniffi.gemstone.GemNavigationRecord
import uniffi.gemstone.GemPaymentRecipient
import uniffi.gemstone.GemTransferData
import uniffi.gemstone.PaymentLink
import uniffi.gemstone.decodeNavigationRecord
import uniffi.gemstone.encodeNavigationRecord
import java.util.Base64

class GemRecordSerializer<T : Any>(name: String, private val wrap: (T) -> GemNavigationRecord, private val unwrap: (GemNavigationRecord) -> T?) : KSerializer<T> {

    override val descriptor: SerialDescriptor = PrimitiveSerialDescriptor(name, PrimitiveKind.STRING)

    override fun serialize(encoder: Encoder, value: T) {
        encoder.encodeString(Base64.getEncoder().encodeToString(encodeNavigationRecord(wrap(value))))
    }

    override fun deserialize(decoder: Decoder): T =
        requireNotNull(unwrap(decodeNavigationRecord(Base64.getDecoder().decode(decoder.decodeString())))) { "${descriptor.serialName} payload holds another record" }
}

inline fun <reified T : Any> gemRecordSerializer(noinline wrap: (T) -> GemNavigationRecord, noinline unwrap: (GemNavigationRecord) -> T?): GemRecordSerializer<T> =
    GemRecordSerializer(T::class.java.simpleName, wrap, unwrap)

val gemRecordSerializers = SerializersModule {
    contextual(GemAmountRequest::class, gemRecordSerializer(GemNavigationRecord::AmountRequest) { (it as? GemNavigationRecord.AmountRequest)?.request })
    contextual(GemPaymentRecipient::class, gemRecordSerializer(GemNavigationRecord::PaymentRecipient) { (it as? GemNavigationRecord.PaymentRecipient)?.payment })
    contextual(PaymentLink::class, gemRecordSerializer(GemNavigationRecord::PaymentLink) { (it as? GemNavigationRecord.PaymentLink)?.link })
    contextual(GemTransferData::class, gemRecordSerializer(GemNavigationRecord::TransferData) { (it as? GemNavigationRecord.TransferData)?.data })
}
