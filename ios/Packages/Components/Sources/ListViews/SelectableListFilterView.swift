// Copyright (c). Gem Wallet. All rights reserved.

import Style
import SwiftUI

public struct SelectableListFilterView<ViewModel: SelectableListAdoptable & SelectableListNavigationAdoptable, Content: View>: View {
    @State private var model: ViewModel

    private let clearTitle: String
    private let onChange: ([ViewModel.Item]) -> Void
    private let listContent: (ViewModel.Item) -> Content

    public init(
        model: ViewModel,
        clearTitle: String,
        onChange: @escaping ([ViewModel.Item]) -> Void,
        listContent: @escaping (ViewModel.Item) -> Content,
    ) {
        _model = State(initialValue: model)
        self.clearTitle = clearTitle
        self.onChange = onChange
        self.listContent = listContent
    }

    public var body: some View {
        SelectableListView(model: $model, listContent: listContent)
            .contentMargins(.top, .scene.top, for: .scrollContent)
            .background(Colors.grayBackground)
            .navigationTitle(model.title)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                if !model.selectedItems.isEmpty {
                    ToolbarClearItem(title: clearTitle) { model.reset() }
                }
            }
            .onChange(of: model.selectedItems) { _, items in
                onChange(Array(items))
            }
    }
}
