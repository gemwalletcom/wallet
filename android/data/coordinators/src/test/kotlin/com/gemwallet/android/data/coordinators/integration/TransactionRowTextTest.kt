package com.gemwallet.android.data.coordinators.integration

import androidx.test.ext.junit.runners.AndroidJUnit4
import com.gemwallet.android.ext.toGem
import com.gemwallet.android.model.text
import com.gemwallet.android.serializer.jsonEncoder
import com.gemwallet.android.testkit.mockAsset
import com.gemwallet.android.testkit.mockAssetId
import com.gemwallet.android.testkit.mockTransaction
import com.gemwallet.android.testkit.mockTransactionAssetValue
import com.gemwallet.android.testkit.mockTransactionListItem
import com.wallet.core.primitives.Chain
import com.wallet.core.primitives.TransactionDirection
import com.wallet.core.primitives.TransactionListItem
import com.wallet.core.primitives.TransactionSwapMetadata
import com.wallet.core.primitives.TransactionType
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.gemstone.GemTransactionRow
import uniffi.gemstone.GemTransactionRowSubtitle
import uniffi.gemstone.transactionRows

@RunWith(AndroidJUnit4::class)
class TransactionRowTextTest {
    private val btcAsset = mockAsset(name = "Bitcoin", symbol = "BTC", decimals = 8u)

    private val ethAsset = mockAsset(id = mockAssetId(chain = Chain.Ethereum), name = "Ethereum", symbol = "ETH", decimals = 18u)

    private fun row(transaction: TransactionListItem): GemTransactionRow = transactionRows(listOf(transaction.toGem())).first()

    @Test
    fun testAddress_transferSelfTransfer() {
        val transaction = mockTransaction(
            type = TransactionType.Transfer,
            direction = TransactionDirection.SelfTransfer,
            from = "bc1qsender",
            to = "bc1qsender",
        )
        val item = mockTransactionListItem(transaction)
        val row = row(item)

        assertEquals(GemTransactionRowSubtitle.ToAddress("bc1qsender"), row.subtitle)
    }

    @Test
    fun testValue_stakeUndelegate() {
        val transaction = mockTransaction(
            type = TransactionType.StakeUndelegate,
            direction = TransactionDirection.Incoming,
            value = "2000000000000000000",
        )
        val item = mockTransactionListItem(transaction, asset = ethAsset)
        val row = row(item)

        assertEquals("2 ETH", row.value.text().orEmpty())
        assertNull(row.equivalentValue.text())
    }

    @Test
    fun testValue_smartContractCall() {
        val transaction = mockTransaction(
            type = TransactionType.SmartContractCall,
            direction = TransactionDirection.Outgoing,
            value = "1000000000000000000",
        )
        val item = mockTransactionListItem(transaction, asset = ethAsset)
        val row = row(item)

        assertEquals("1 ETH", row.value.text().orEmpty())
        assertNull(row.equivalentValue.text())
    }

    @Test
    fun testValue_swapMissingMetadata() {
        val transaction = mockTransaction(
            type = TransactionType.Swap,
            direction = TransactionDirection.Outgoing,
            value = "90000000000000000",
            metadata = null,
        )
        val item = mockTransactionListItem(transaction, asset = ethAsset)
        val row = row(item)

        assertEquals("", row.value.text().orEmpty())
        assertNull(row.equivalentValue.text())
    }

    @Test
    fun testValue_swapInvalidValues() {
        val swapMetadata = TransactionSwapMetadata(
            from = mockTransactionAssetValue(btcAsset.id, "1.5"),
            to = mockTransactionAssetValue(ethAsset.id, ""),
        )
        val transaction = mockTransaction(
            type = TransactionType.Swap,
            assetId = btcAsset.id,
            metadata = jsonEncoder.encodeToString(TransactionSwapMetadata.serializer(), swapMetadata),
        )
        val row = row(
            mockTransactionListItem(
                transaction = transaction,
                assets = listOf(btcAsset, ethAsset),
            ),
        )

        assertEquals("", row.value.text().orEmpty())
        assertNull(row.equivalentValue.text())
    }

    @Test
    fun testValue_smallAmount() {
        val transaction = mockTransaction(
            type = TransactionType.Transfer,
            direction = TransactionDirection.Outgoing,
            value = "1345",
        )
        val item = mockTransactionListItem(transaction, asset = btcAsset)
        val row = row(item)

        assertEquals("-<0.0001 BTC", row.value.text().orEmpty())
    }
}
