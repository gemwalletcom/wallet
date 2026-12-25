package com.gemwallet.android.ui.integration

import android.content.Context
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.test.junit4.StateRestorationTester
import androidx.compose.ui.test.junit4.v2.createComposeRule
import androidx.compose.ui.test.onNodeWithContentDescription
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.performClick
import androidx.test.core.app.ApplicationProvider
import androidx.test.ext.junit.runners.AndroidJUnit4
import com.gemwallet.android.ext.toGem
import com.gemwallet.android.ui.R
import com.gemwallet.android.ui.components.filters.TransactionsFilter
import com.gemwallet.android.ui.theme.WalletTheme
import com.wallet.core.primitives.WalletType
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import uniffi.gemstone.GemTransactionFilter
import uniffi.gemstone.newTransactionsFilterSession

@RunWith(AndroidJUnit4::class)
class TransactionsFilterTest {
    @get:Rule
    val composeRule = createComposeRule()

    private val context = ApplicationProvider.getApplicationContext<Context>()
    private var session by mutableStateOf(newTransactionsFilterSession(emptyList(), WalletType.Multicoin.toGem()))
    private var isVisible by mutableStateOf(true)

    @Test
    fun picksApplyTogetherWhenTheSheetIsConfirmed() {
        showFilter()
        pickType(R.string.wallet_swap)
        pickType(R.string.wallet_stake)
        assertEquals(emptyList<GemTransactionFilter>(), session.selectedTypes)

        confirm()

        assertEquals(listOf(GemTransactionFilter.SWAPS, GemTransactionFilter.STAKE), session.selectedTypes)
    }

    @Test
    fun closingTheSheetDropsItsPicks() {
        showFilter()
        pickType(R.string.wallet_swap)
        composeRule.onNodeWithContentDescription(context.getString(R.string.common_close)).performClick()
        composeRule.waitForIdle()

        isVisible = true
        confirm()

        assertEquals(emptyList<GemTransactionFilter>(), session.selectedTypes)
    }

    @Test
    fun clearingIsSavedOnlyWhenTheSheetIsConfirmed() {
        session = session.onTypes(listOf(GemTransactionFilter.SWAPS))
        showFilter()
        composeRule.onNodeWithText(context.getString(R.string.filter_clear)).performClick()
        assertEquals(listOf(GemTransactionFilter.SWAPS), session.selectedTypes)

        confirm()

        assertEquals(emptyList<GemTransactionFilter>(), session.selectedTypes)
    }

    @Test
    fun unsavedPicksSurviveRecreation() {
        val restoration = StateRestorationTester(composeRule)
        restoration.setContent { FilterContent() }
        pickType(R.string.wallet_swap)

        restoration.emulateSavedInstanceStateRestore()
        confirm()

        assertEquals(listOf(GemTransactionFilter.SWAPS), session.selectedTypes)
    }

    private fun showFilter() {
        composeRule.setContent { FilterContent() }
    }

    @Composable
    private fun FilterContent() {
        WalletTheme {
            TransactionsFilter(
                isVisible = isVisible,
                filter = session,
                onConfirm = {
                    session = it
                    isVisible = false
                },
                onDismissRequest = { isVisible = false },
            )
        }
    }

    private fun pickType(label: Int) {
        composeRule.onNodeWithText(context.getString(R.string.filter_types)).performClick()
        composeRule.onNodeWithText(context.getString(label)).performClick()
        composeRule.onNodeWithContentDescription(context.getString(R.string.common_back)).performClick()
    }

    private fun confirm() {
        composeRule.onNodeWithContentDescription(context.getString(R.string.common_done)).performClick()
        composeRule.waitForIdle()
    }
}
