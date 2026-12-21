package com.gemwallet.android.features.transfer.viewmodels.confirm

import com.gemwallet.android.testkit.mockGemConfirmSnapshot
import uniffi.gemstone.AssetId
import uniffi.gemstone.GemConfirmFeeSelection
import uniffi.gemstone.GemConfirmPhase
import uniffi.gemstone.GemConfirmSnapshot
import uniffi.gemstone.GemConfirmation
import uniffi.gemstone.GemSubmitOutcome
import uniffi.gemstone.NoHandle

internal class ScriptedConfirmation(
    var current: GemConfirmSnapshot = mockGemConfirmSnapshot(revision = 1u, phase = GemConfirmPhase.LOADING),
    var sendStarts: Boolean = true,
    var outcome: GemSubmitOutcome = GemSubmitOutcome.Skipped,
    var onLoad: suspend (revision: ULong) -> Unit = {},
    private val answer: ScriptedConfirmation.(Call) -> GemConfirmSnapshot? = { null },
) : GemConfirmation(NoHandle) {

    sealed interface Call {
        data class SelectFee(val selection: GemConfirmFeeSelection) : Call
        data class SelectFeeAsset(val assetId: AssetId) : Call
        data class SelectPaymentAsset(val assetId: AssetId) : Call
        data object Reload : Call
        data object Refresh : Call
        data class Preload(val revision: ULong) : Call
        data class Load(val revision: ULong) : Call
        data class SheetShown(val revision: ULong) : Call
        data class StartSend(val revision: ULong) : Call
        data object CancelSend : Call
        data object Submit : Call
    }

    val calls = mutableListOf<Call>()

    inline fun <reified T : Call> count() = calls.count { it is T }

    fun nextRevision() = current.copy(revision = current.revision + 1u, phase = GemConfirmPhase.LOADING, action = null)

    override fun snapshot() = current

    override fun selectFee(selection: GemConfirmFeeSelection) = record(Call.SelectFee(selection))

    override fun selectFeeAsset(assetId: AssetId) = record(Call.SelectFeeAsset(assetId))

    override fun selectPaymentAsset(assetId: AssetId) = record(Call.SelectPaymentAsset(assetId))

    override fun reload() = record(Call.Reload)

    override fun refresh() = record(Call.Refresh)

    override suspend fun preload(revision: ULong) = record(Call.Preload(revision))

    override suspend fun load(revision: ULong) {
        calls += Call.Load(revision)
        onLoad(revision)
        answer(Call.Load(revision))?.let { current = it }
    }

    override fun sheetShown(revision: ULong) = record(Call.SheetShown(revision))

    override fun startSend(revision: ULong): Boolean {
        record(Call.StartSend(revision))
        return sendStarts
    }

    override fun cancelSend() = record(Call.CancelSend)

    override suspend fun submit(): GemSubmitOutcome {
        record(Call.Submit)
        return outcome
    }

    private fun record(call: Call) {
        calls += call
        answer(call)?.let { current = it }
    }
}
