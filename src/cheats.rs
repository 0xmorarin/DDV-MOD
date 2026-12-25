//! DDV 1.26.10 (Steam) のパッチ定義。RVA は GameAssembly.dll 基準。
//! `old` が一致しない場合は適用しない(ゲーム更新時の誤書き込み防止)。

pub struct Patch {
    pub rva: usize,
    pub old: &'static [u8],
    pub new: &'static [u8],
}

pub struct Cheat {
    pub id: &'static str,
    pub label: &'static str,
    /// true: 指定キー/LT を押している間だけ有効
    pub hold: bool,
    pub patches: &'static [Patch],
}

const RET_TRUE: &[u8] = &[0xB8, 1, 0, 0, 0, 0xC3]; // mov eax,1 ; ret

pub const CHEATS: &[Cheat] = &[
    Cheat {
        id: "energy_no_decrease",
        label: "エネルギーが減らない",
        hold: false,
        // Meta.ProfilePlayer.SpendMana: sub [rbx+68h],edi → nop
        patches: &[Patch { rva: 0x4ce523c, old: &[0x29, 0x7B, 0x68], new: &[0x90, 0x90, 0x90] }],
    },
    Cheat {
        id: "no_consume_items",
        label: "アイテムを消費しない (LT / V を押している間)",
        hold: true,
        // Meta.ContainerInventory.RemoveItem (2種)
        patches: &[
            Patch { rva: 0x4337280, old: &[0x4C, 0x89, 0x4C, 0x24, 0x20, 0x48], new: RET_TRUE },
            Patch { rva: 0x4337710, old: &[0x48, 0x89, 0x5C, 0x24, 0x18, 0x4C], new: RET_TRUE },
        ],
    },
    Cheat {
        id: "cook_keep_items",
        label: "料理の材料が減らない",
        hold: false,
        // Meta.CookWithIngredients...RemoveIngredients / RemoveItemFromInventories
        patches: &[
            Patch { rva: 0x476d340, old: &[0x48], new: &[0xC3] },
            Patch { rva: 0x476d560, old: &[0x40], new: &[0xC3] },
        ],
    },
];
