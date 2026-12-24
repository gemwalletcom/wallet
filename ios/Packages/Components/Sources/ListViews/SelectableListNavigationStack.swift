// Copyright (c). Gem Wallet. All rights reserved.

import Style
import SwiftUI

public protocol SelectableListNavigationAdoptable {
    var title: String { get }
}

public struct SelectableListNavigationStack<ViewModel: SelectableListAdoptable & SelectableListNavigationAdoptable, Content: View>: View {
    public typealias ListContent = (_ item: ViewModel.Item, _ isSelected: Bool) -> Content
    public typealias Confirm = ([ViewModel.Item]) -> Void

    @State private var model: ViewModel

    private let onConfirm: Confirm
    private let listContent: ListContent

    public init(
        model: ViewModel,
        onConfirm: @escaping Confirm,
        listContent: @escaping ListContent,
    ) {
        _model = State(initialValue: model)
        self.onConfirm = onConfirm
        self.listContent = listContent
    }

    public var body: some View {
        NavigationStack {
            SelectableListView(
                model: $model,
                listContent: { listContent($0, model.selectedItems.contains($0)) },
            )
            .padding(.bottom, .scene.bottom)
            .contentMargins([.top], .medium, for: .scrollContent)
            .navigationTitle(model.title)
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarDismissItem()
                ToolbarConfirmItem(isEnabled: !model.selectedItems.isEmpty) {
                    onConfirm(Array(model.selectedItems))
                }
            }
        }
        .sheetPresentation(.forCurrentDeviceSize(expandable: true))
    }
}
