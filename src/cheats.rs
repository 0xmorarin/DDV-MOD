//! DDV 1.26.10 (Steam) のパッチ定義。RVA は GameAssembly.dll 基準。
//! `old` が一致しない場合は適用しない(ゲーム更新時の誤書き込み防止)。

pub enum Op {
    B(&'static [u8]),
    /// base + RVA を imm64 として埋め込む
    Abs(usize),
    /// base + RVA への jmp rel32
    Jmp(usize),
    /// base + RVA への call rel32
    Call(usize),
}
use Op::*;

pub enum New {
    Bytes(&'static [u8]),
    /// 確保した領域のコードへ jmp する(余りは nop)
    Cave(&'static [Op]),
}
use New::*;

pub struct Patch {
    pub rva: usize,
    pub old: &'static [u8],
    pub new: New,
}

#[derive(Clone, Copy, PartialEq)]
pub enum Hold { No, LtV, RbB }

pub struct Cheat {
    pub id: &'static str,
    pub label: &'static str,
    /// 押している間だけ有効にするキー
    pub hold: Hold,
    /// 同じグループからは1つだけ選べる (空なら単独の項目)
    pub group: &'static str,
    pub patches: &'static [Patch],
}

const RET: New = Bytes(&[0xC3]);
const RET_TRUE: New = Bytes(&[0xB8, 1, 0, 0, 0, 0xC3]); // mov eax,1 ; ret
const NOP2: New = Bytes(&[0x90, 0x90]);
const NOP3: New = Bytes(&[0x90, 0x90, 0x90]);
const NOP5: New = Bytes(&[0x0F, 0x1F, 0x44, 0, 0]);
const NOP6: New = Bytes(&[0x66, 0x0F, 0x1F, 0x44, 0, 0]);
const EAX_0: New = Bytes(&[0x31, 0xC0, 0x0F, 0x1F, 0]); // call → xor eax,eax
const EAX_1: New = Bytes(&[0xB8, 1, 0, 0, 0]); // call → mov eax,1

const fn p(rva: usize, old: &'static [u8], new: New) -> Patch { Patch { rva, old, new } }

/// Definitions.Items.CurrencyItem の TypeInfo
pub const CURRENCY_TYPEINFO: usize = 0x99AC9D8;
/// SetNewCurrenciesAmount 内の AddCurrency 呼び出しの戻り先
pub const SET_CURRENCIES_RET: usize = 0x4ce2ff1;

/// 通貨の種類を CurrencyItem の静的フィールドと比べる共通部分。
/// 既知のゲーム内通貨なら apply へ、オンライン専用の通貨 (IsOnlineOnly = ムーンストーン +8 と PixelDust +14h)・未知の通貨・未初期化なら続く native へ。
/// ストア別のムーンストーン (HardGem_*) は未知の通貨として native になる。
macro_rules! guard {
    ($modrm:literal, $apply:literal) => {
        B(&[
            0x4D, 0x8B, 0x12, //                         mov r10,[r10]
            0x4D, 0x85, 0xD2, 0x74, 97, //               test r10,r10 ; je native
            0x41, 0xF6, 0xC2, 0x01, 0x75, 91, //         test r10b,1 ; jne native
            0x41, 0x83, 0xBA, 0xE4, 0, 0, 0, 0, 0x74, 81, // cmp dword [r10+E4h],0 ; je native
            0x4D, 0x8B, 0x92, 0xB8, 0, 0, 0, //          mov r10,[r10+B8h]
            0x41, 0x3B, $modrm, 0x08, 0x74, 68, //       HardCurrencyItem → native
            0x41, 0x3B, $modrm, 0x04, 0x74, $apply + 62, // SoftCurrencyItem
            0x41, 0x3B, $modrm, 0x0C, 0x74, $apply + 56, // SocialCurrencyItem
            0x41, 0x3B, $modrm, 0x10, 0x74, $apply + 50, // TicketCurrencyItem
            0x41, 0x3B, $modrm, 0x14, 0x74, 44, //          PixelDustCurrencyItem → native
            0x41, 0x3B, $modrm, 0x18, 0x74, $apply + 38, // DreamDustCurrencyItem
            0x41, 0x3B, $modrm, 0x1C, 0x74, $apply + 32, // WishTokenCurrencyItem
            0x41, 0x3B, $modrm, 0x20, 0x74, $apply + 26, // DustCurrencyItem
            0x41, 0x3B, $modrm, 0x24, 0x74, $apply + 20, // MistCurrencyItem
            0x41, 0x3B, $modrm, 0x28, 0x74, $apply + 14, // DaisyCoinItem
            0x41, 0x3B, $modrm, 0x2C, 0x74, $apply + 8, //  StoryBookMagicItem
            0x0F, 0x1F, 0x84, 0, 0, 0, 0, 0, //          nop
        ])
    };
}

/// Meta.Online.Client.Update (毎フレーム、rbx = Client) で、今の天候が違えば上書きする。
/// il2cpp_string_new と WeatherOverrideState.SetWeatherOverride を呼ぶ。
macro_rules! weather {
    ($id:literal, $label:literal, $name:literal) => {
        Cheat { id: $id, label: $label, hold: Hold::No, group: "天候の固定", patches: &[p(
            0x51ee291, &[0x48, 0x8B, 0x8B, 0xF0, 0x00, 0x00, 0x00], Cave(&[
            B(&[
                0x48, 0x8B, 0x83, 0xB8, 0, 0, 0, //    mov rax,[rbx+B8h] (Profile)
                0x48, 0x85, 0xC0, 0x74, 96, //         null → out
                0x48, 0x8B, 0x48, 0x30, //             mov rcx,[rax+30h] (ProfileWorld)
                0x48, 0x85, 0xC9, 0x74, 87, //         null → out
                0x48, 0x8B, 0x89, 0xE0, 0, 0, 0, //    mov rcx,[rcx+E0h] (currentWeather)
                0x48, 0x85, 0xC9, 0x74, 33, //         null → set
                0x8B, 0x51, 0x10, //                   mov edx,[rcx+10h] (長さ)
                0x83, 0xFA, $name.len() as u8, 0x75, 25, // 違えば → set
                0x4C, 0x8D, 0x05, 72, 0, 0, 0, //      lea r8,[名前]
                0x0F, 0xB7, 0x44, 0x51, 0x12, //       loop: movzx eax,word [rcx+rdx*2+12h]
                0x41, 0x3A, 0x44, 0x10, 0xFF, //       cmp al,[r8+rdx-1]
                0x75, 6, 0xFF, 0xCA, 0x75, 0xF0, //    jne set ; dec edx ; jne loop
                0xEB, 42, //                           一致 → out
                0x48, 0x8D, 0x0D, 47, 0, 0, 0, //      set: lea rcx,[名前]
            ]),
            Call(IL2CPP_STRING_NEW),
            B(&[
                0x48, 0x8B, 0x8B, 0xB8, 0, 0, 0, //    mov rcx,[rbx+B8h]
                0x48, 0x8B, 0x89, 0x90, 1, 0, 0, //    mov rcx,[rcx+190h] (WeatherSystemState)
                0x48, 0x89, 0xC2, //                   mov rdx,rax
                0x48, 0x85, 0xC9, 0x74, 8, //          null → out
                0x45, 0x31, 0xC0, //                   xor r8d,r8d
            ]),
            Call(SET_WEATHER),
            B(&[0x48, 0x8B, 0x8B, 0xF0, 0, 0, 0]), //  out: 元の命令
            Jmp(0x51ee298),
            B(concat!($name, "\0").as_bytes()),
        ]))] }
    };
}
pub const IL2CPP_STRING_NEW: usize = 0x6414a0;
pub const SET_WEATHER: usize = 0x4d82820;

/// StartFishing.Response.ApplyThis: 選ばれた魚のレア度が $r でなければ $r で選び直す
macro_rules! fish {
    ($id:literal, $label:literal, $r:literal) => {
        Cheat { id: $id, label: $label, hold: Hold::No, group: "魚のレア度を固定", patches: &[
            p(0x474cf08, &[0x7E, 0x18], NOP2),
            p(0x474cf13, &[0x83, 0x78, 0x18, 0x01, 0x75, 0x09], Bytes(&[0x83, 0x78, 0x18, $r, 0x74, 0x09])),
            // al = [rax+48h] | [rsp+30h] ; 0 でなければ選び直す
            p(0x474cfec, &[0x0F, 0xB6, 0x40, 0x48, 0x38, 0x44, 0x24, 0x30], Bytes(&[0x8A, 0x40, 0x48, 0x0A, 0x44, 0x24, 0x30, 0x90])),
            p(0x474d041, &[0xC7, 0x40, 0x18, 0x03, 0x00, 0x00, 0x00], Bytes(&[0xC7, 0x40, 0x18, $r, 0, 0, 0])),
        ] }
    };
}

/// SendBoardGameResult.Response.ApplyThis (スクランブルコイン)
macro_rules! board {
    ($id:literal, $label:literal, $n:literal) => {
        Cheat { id: $id, label: $label, hold: Hold::No, group: "スクランブルコインの獲得ポイント", patches: &[
            // 1日1回の制限と結果の判定を飛ばす
            p(0x4902573, &[0x75, 0x38], Bytes(&[0xEB, 0x38])),
            p(0x49025be, &[0x0F, 0x85, 0xD0, 0x03, 0x00, 0x00], Bytes(&[0xE9, 0xD1, 0x03, 0x00, 0x00, 0x90])),
            // 常に勝利として扱う
            p(0x4902d0f, &[0x8B, 0x49, 0x30], Bytes(&[0x31, 0xC9, 0x90])),
            // 加算値: lea eax,[r8+n]
            p(0x4902e3d, &[0x41, 0x8D, 0x04, 0x10], Bytes(&[0x41, 0x8D, 0x40, $n])),
        ] }
    };
}

const fn le(v: u32, i: usize) -> u8 { (v >> (8 * i)) as u8 }

/// 「全アイテムを入手」のグループ名。この項目は起動のたびにオフから始める。
pub const GET_ALL: &str = "全アイテムを入手 (ワードローブを開いた時)";

/// WardrobeMenu.OnFocusIn の RefreshContent 直前 (r14 = this) で、
/// 種類 $t・ID が $lo 以上 $hi 未満のアイテムすべてに Client.DebugAddItem を呼ぶ。
macro_rules! get_all {
    ($id:literal, $label:literal, $t:literal, $lo:literal, $hi:literal $(, $extra:expr)*) => {
        get_all!(@ $id, $label, Cave(&[
            B(&[
                0x48, 0x83, 0xEC, 0x50, // sub rsp,50h
                0x48, 0x89, 0x74, 0x24, 0x28, // rsi, rdi, rbp, rbx を退避
                0x48, 0x89, 0x7C, 0x24, 0x30,
                0x48, 0x89, 0x6C, 0x24, 0x38,
                0x48, 0x89, 0x5C, 0x24, 0x40,
                0x31, 0xC9,
            ]),
            Call(0xc02d60), // MissionManager.get_MetaClient
            B(&[
                0x48, 0x85, 0xC0,
                0x0F, 0x84, 0x70, 0x00, 0x00, 0x00, // → done
                0x48, 0x89, 0xC6, // mov rsi,rax (Client)
                0x31, 0xC9,
            ]),
            Call(0x426e1c0), // ItemDatabase.get_Instance
            B(&[
                0x48, 0x85, 0xC0,
                0x0F, 0x84, 0x5D, 0x00, 0x00, 0x00, // → done
                0x48, 0x89, 0xC1,
                0xBA, le($t, 0), le($t, 1), le($t, 2), le($t, 3), // mov edx,種類
                0x45, 0x31, 0xC0,
            ]),
            Call(0x426af10), // ItemDatabase.GetAllByType (実体は配列)
            B(&[
                0x48, 0x85, 0xC0,
                0x0F, 0x84, 0x44, 0x00, 0x00, 0x00, // → done
                0x48, 0x89, 0xC7, // mov rdi,rax
                0x31, 0xED, // xor ebp,ebp
                // loop:
                0x3B, 0x6F, 0x18, // cmp ebp,[rdi+18h]
                0x7D, 0x3A, // → done
                0x48, 0x8B, 0x44, 0xEF, 0x20, // mov rax,[rdi+rbp*8+20h]
                0xFF, 0xC5,
                0x48, 0x85, 0xC0,
                0x74, 0xEF, // → loop
                0x8B, 0x58, 0x18, // mov ebx,[rax+18h] (ID)
                0x81, 0xFB, le($lo, 0), le($lo, 1), le($lo, 2), le($lo, 3), // cmp ebx,下限
                0x72, 0xE4, // → loop
                0x81, 0xFB, le($hi, 0), le($hi, 1), le($hi, 2), le($hi, 3), // cmp ebx,上限
                0x73, 0xDC, // → loop
                0x41, 0xB8, 0x01, 0x00, 0x00, 0x00, // mov r8d,1
                0x48, 0x83, 0x64, 0x24, 0x20, 0x00, // and qword [rsp+20h],0
                0x45, 0x31, 0xC9,
                0x89, 0xDA, // mov edx,ebx
                0x48, 0x89, 0xF1,
            ]),
            Call(0x5206a30), // Client.DebugAddItem
            B(&[
                0xEB, 0xC1, // → loop
                // done:
                0x48, 0x8B, 0x74, 0x24, 0x28, // 復元
                0x48, 0x8B, 0x7C, 0x24, 0x30,
                0x48, 0x8B, 0x6C, 0x24, 0x38,
                0x48, 0x8B, 0x5C, 0x24, 0x40,
                0x48, 0x83, 0xC4, 0x50,
                0x45, 0x33, 0xC0, 0x33, 0xD2, 0x49, 0x8B, 0xCE, // 元の命令
            ]),
            Jmp(0x6ba2a1e),
        ]) $(, $extra)*)
    };
    // 所持数が 999 になるように足す
    (fill $id:literal, $label:literal, $t:literal, $lo:literal, $hi:literal) => {
        get_all!(@ $id, $label, Cave(&[
            B(&[
                0x48, 0x83, 0xEC, 0x50, // sub rsp,50h
                0x48, 0x89, 0x74, 0x24, 0x28, // rsi, rdi, rbp, rbx を退避
                0x48, 0x89, 0x7C, 0x24, 0x30,
                0x48, 0x89, 0x6C, 0x24, 0x38,
                0x48, 0x89, 0x5C, 0x24, 0x40,
                0x31, 0xC9,
            ]),
            Call(0xc02d60), // MissionManager.get_MetaClient
            B(&[
                0x48, 0x85, 0xC0,
                0x0F, 0x84, 0xA8, 0x00, 0x00, 0x00, // → done
                0x48, 0x89, 0xC6, // mov rsi,rax (Client)
                0x48, 0x8B, 0x80, 0xB8, 0x00, 0x00, 0x00, // mov rax,[rax+B8h] (Profile)
                0x48, 0x85, 0xC0,
                0x0F, 0x84, 0x95, 0x00, 0x00, 0x00, // → done
                0x48, 0x83, 0x78, 0x28, 0x00, // cmp [rax+28h],0 (ProfilePlayer)
                0x0F, 0x84, 0x8A, 0x00, 0x00, 0x00, // → done
                0x31, 0xC9,
            ]),
            Call(0x426e1c0), // ItemDatabase.get_Instance
            B(&[
                0x48, 0x85, 0xC0,
                0x0F, 0x84, 0x7A, 0x00, 0x00, 0x00, // → done
                0x48, 0x89, 0xC1,
                0xBA, le($t, 0), le($t, 1), le($t, 2), le($t, 3), // mov edx,種類
                0x45, 0x31, 0xC0,
            ]),
            Call(0x426af10), // ItemDatabase.GetAllByType (実体は配列)
            B(&[
                0x48, 0x85, 0xC0,
                0x0F, 0x84, 0x61, 0x00, 0x00, 0x00, // → done
                0x48, 0x89, 0xC7, // mov rdi,rax
                0x31, 0xED, // xor ebp,ebp
                // loop:
                0x3B, 0x6F, 0x18, // cmp ebp,[rdi+18h]
                0x7D, 0x57, // → done
                0x48, 0x8B, 0x44, 0xEF, 0x20, // mov rax,[rdi+rbp*8+20h]
                0xFF, 0xC5,
                0x48, 0x85, 0xC0,
                0x74, 0xEF, // → loop
                0x8B, 0x58, 0x18, // mov ebx,[rax+18h] (ID)
                0x81, 0xFB, le($lo, 0), le($lo, 1), le($lo, 2), le($lo, 3), // cmp ebx,下限
                0x72, 0xE4, // → loop
                0x81, 0xFB, le($hi, 0), le($hi, 1), le($hi, 2), le($hi, 3), // cmp ebx,上限
                0x73, 0xDC, // → loop
                0x48, 0x8B, 0x8E, 0xB8, 0x00, 0x00, 0x00, // mov rcx,[rsi+B8h]
                0x48, 0x8B, 0x49, 0x28, // mov rcx,[rcx+28h]
                0x89, 0xDA,
                0x45, 0x31, 0xC0,
                0x45, 0x31, 0xC9,
            ]),
            Call(0x4cd3410), // ProfilePlayer.GetItemAmount
            B(&[
                0x41, 0xB8, 0xE7, 0x03, 0x00, 0x00, // mov r8d,999
                0x41, 0x29, 0xC0, // sub r8d,eax
                0x7E, 0xB9, // → loop
                0x48, 0x83, 0x64, 0x24, 0x20, 0x00, // and qword [rsp+20h],0
                0x45, 0x31, 0xC9,
                0x89, 0xDA, // mov edx,ebx
                0x48, 0x89, 0xF1,
            ]),
            Call(0x5206a30), // Client.DebugAddItem
            B(&[
                0xEB, 0xA4, // → loop
                // done:
                0x48, 0x8B, 0x74, 0x24, 0x28, // 復元
                0x48, 0x8B, 0x7C, 0x24, 0x30,
                0x48, 0x8B, 0x6C, 0x24, 0x38,
                0x48, 0x8B, 0x5C, 0x24, 0x40,
                0x48, 0x83, 0xC4, 0x50,
                0x45, 0x33, 0xC0, 0x33, 0xD2, 0x49, 0x8B, 0xCE, // 元の命令
            ]),
            Jmp(0x6ba2a1e),
        ]))
    };
    (@ $id:literal, $label:literal, $cave:expr $(, $extra:expr)*) => {
        Cheat { id: $id, label: $label, hold: Hold::No, group: GET_ALL, patches: &[
            p(0x6ba2a16, &[0x45, 0x33, 0xC0, 0x33, 0xD2, 0x49, 0x8B, 0xCE], $cave),
            // DebugAddItem.Response.ApplyThis: 開発用設定の確認
            p(0x465890f, &[0x0F, 0x84, 0xB5, 0x0C, 0x00, 0x00], NOP6),
            $($extra,)*
        ] }
    };
}

pub const CHEATS: &[Cheat] = &[
    Cheat {
        id: "energy_no_decrease",
        label: "エネルギーが減らない",
        hold: Hold::No,
        group: "",
        // Meta.ProfilePlayer.SpendMana: sub [rbx+68h],edi
        patches: &[p(0x4ce523c, &[0x29, 0x7B, 0x68], NOP3)],
    },
    Cheat {
        id: "currency_no_decrease",
        label: "通貨が減らない (オンライン同期の通貨は対象外)",
        hold: Hold::No,
        group: "",
        // Meta.ProfilePlayer.SpendCurrency の入口。edx = 通貨
        patches: &[p(0x4ce31b0, &[0x48, 0x89, 0x5C, 0x24, 0x20], Cave(&[
            B(&[0x49, 0xBA]), Abs(CURRENCY_TYPEINFO), // mov r10,imm64
            guard!(0x52, 10),
            // native
            B(&[0x48, 0x89, 0x5C, 0x24, 0x20]), Jmp(0x4ce31b5),
            // apply: xor eax,eax ; ret
            B(&[0x31, 0xC0, 0xC3]),
        ]))],
    },
    Cheat {
        id: "currency_max",
        label: "通貨の獲得時に最大にする (オンライン同期の通貨は対象外)",
        hold: Hold::No,
        group: "",
        // Meta.ProfilePlayer.AddCurrency の上限処理。ebx = 通貨
        patches: &[p(0x4ce2c25, &[0x7E, 0x0A, 0xBF, 0xFF, 0xFF, 0xFF, 0x7F], Cave(&[
            B(&[0x0F, 0x8F, 137, 0, 0, 0]), // jg apply (本来の上限処理)
            // SetNewCurrenciesAmount (残高の同期) からの呼び出しは native
            B(&[0x49, 0xBB]), Abs(SET_CURRENCIES_RET), // mov r11,imm64
            B(&[0x4C, 0x39, 0x5C, 0x24, 0x38, 0x74, 115]), // cmp [rsp+38h],r11 ; je native
            B(&[0x49, 0xBA]), Abs(CURRENCY_TYPEINFO),
            guard!(0x5A, 5),
            // native
            Jmp(0x4ce2c31),
            // apply: mov edi,7FFFFFFFh
            B(&[0xBF, 0xFF, 0xFF, 0xFF, 0x7F]), Jmp(0x4ce2c2c),
        ]))],
    },
    Cheat {
        id: "no_consume_items",
        label: "アイテムを消費しない (LT / V を押している間)",
        hold: Hold::LtV,
        group: "",
        // Meta.ContainerInventory.RemoveItem (2種)
        patches: &[
            p(0x4337280, &[0x4C, 0x89, 0x4C, 0x24, 0x20, 0x48], RET_TRUE),
            p(0x4337710, &[0x48, 0x89, 0x5C, 0x24, 0x18, 0x4C], RET_TRUE),
        ],
    },
    Cheat {
        id: "free_craft",
        label: "素材なしでクラフト",
        hold: Hold::No,
        group: "",
        patches: &[
            // CraftWithRecipe.TryConsumeIngredients: GetMissingIngredientCount → 0
            p(0x4790e6f, &[0xE8, 0x9C, 0xFC, 0xFF, 0xFF], EAX_0),
            // CraftWithRecipe.Response.ApplyThis: RemoveItemEx → true
            p(0x4794193, &[0xE8, 0x58, 0x12, 0x54, 0], EAX_1),
        ],
    },
    Cheat {
        id: "cook_keep_items",
        label: "料理の材料が減らない",
        hold: Hold::No,
        group: "",
        // CookWithIngredients...RemoveIngredients / RemoveItemFromInventories
        patches: &[p(0x476d340, &[0x48], RET), p(0x476d560, &[0x40], RET)],
    },
    Cheat {
        id: "always_critical",
        label: "大成功が必ず発生",
        hold: Hold::No,
        group: "",
        patches: &[
            // CriticalSuccess.ShouldTriggerCriticalSuccess: jne → jmp
            p(0x4bf36af, &[0x0F, 0x85, 8, 1, 0, 0], Bytes(&[0xE9, 9, 1, 0, 0, 0x90])),
            // CriticalSuccess.IsInCooldown: jne → jmp
            p(0x4bf321f, &[0x75, 0x7A], Bytes(&[0xEB, 0x7A])),
        ],
    },
    Cheat {
        id: "always_bonus",
        label: "作業のボーナス報酬が必ず発生",
        hold: Hold::No,
        group: "",
        // ActivityBonusReward.TryToSpawnBonusReward: jl → jmp
        patches: &[p(0x4be3c1a, &[0x7C, 0x0B], Bytes(&[0xEB, 0x0B]))],
    },
    Cheat {
        id: "easy_gardening",
        label: "植えた作物がすぐ育つ",
        hold: Hold::No,
        group: "",
        // PlantSeed.Response.ApplyThis: DateTime + 成長時間 → DateTime (mov rax,rcx)
        patches: &[p(0x4736084, &[0xE8, 0x27, 0xB2, 0xD2, 0], Bytes(&[0x48, 0x89, 0xC8, 0x66, 0x90]))],
    },
    Cheat {
        id: "inf_harvest",
        label: "作物を何度でも収穫",
        hold: Hold::No,
        group: "",
        // HarvestGardeningSlot.Response.ApplyThis: UpdateProduction / UpdateGardeningSlotState
        patches: &[
            p(0x473c763, &[0xE8, 0xA8, 8, 0, 0], NOP5),
            p(0x473c974, &[0xE8, 0x47, 0x0A, 0, 0], NOP5),
            // GardeningBurningState.Clear: 展開された UpdatePostHarvestState を飛ばす
            p(0x4becb73, &[0x0F, 0x85, 0xF1, 0x01, 0x00, 0x00], Bytes(&[0xE9, 0xF2, 1, 0, 0, 0x90])),
        ],
    },
    Cheat {
        id: "inf_mining",
        label: "岩を何度でも採掘",
        hold: Hold::No,
        group: "",
        // HitMiningRock: 採掘時刻を null のままにする
        patches: &[p(0x477754d, &[0xE8, 0x2E, 0x19, 0xFD, 0xFE], EAX_0)],
    },
    Cheat {
        id: "easy_critter",
        label: "動物とすぐ仲良くなれる",
        hold: Hold::No,
        group: "",
        patches: &[
            // FeedCritter.Response.ApplyThis: GetItemQuantity → 1
            p(0x47a6803, &[0xE8, 0x48, 0x1B, 0x53, 0xFF], EAX_1),
            // 必要回数の判定 jl を無効化
            p(0x47a6b41, &[0x7C, 0x6D], NOP2),
        ],
    },
    Cheat {
        id: "friendship_max",
        label: "住民の親密度を最大に (増加時)",
        hold: Hold::No,
        group: "",
        // Character.AddFriendship: mov ebx,1E366h ; mov [rsp+90h],rsi
        patches: &[p(
            0x4b8e0a2,
            &[0x8B, 0x5F, 0x24, 0x48, 0x89, 0xB4, 0x24, 0x90, 0, 0, 0, 0x41, 0x03, 0xDF],
            Bytes(&[0xBB, 0x66, 0xE3, 1, 0, 0x48, 0x89, 0xB4, 0x24, 0x90, 0, 0, 0, 0x90]),
        )],
    },
    Cheat {
        id: "pet_max",
        label: "ペットの親密度を最大に (増加時)",
        hold: Hold::No,
        group: "",
        // Pet.AddFriendshipXp: 加算量を最大までの残りにする
        patches: &[p(0x4be04da, &[0x0F, 0x4E, 0xF5], NOP3)],
    },
    Cheat {
        id: "mount_max",
        label: "乗り物の絆を最大に (増加時)",
        hold: Hold::No,
        group: "",
        // Mount.AddBondingPoints: mov r9d,1E366h ; mov [rsi+28h],r9d
        patches: &[p(0x4d188ae, &[0x46, 0x8D, 0x0C, 0x3F, 0x44, 0x89, 0x4E, 0x28], Cave(&[
            B(&[0x41, 0xB9, 0x66, 0xE3, 1, 0, 0x44, 0x89, 0x4E, 0x28]), Jmp(0x4d188b6),
        ]))],
    },
    Cheat {
        id: "xp_max",
        label: "プレイヤー経験値を最大に (増加時)",
        hold: Hold::No,
        group: "",
        // ProfilePlayer.AddPlayerXp: mov dword [r15+24h],0FFE80h
        patches: &[p(0x4cd2e48, &[0x44, 0x89, 0xAC, 0x24, 8, 1, 0, 0, 0x41, 0x01, 0x77, 0x24], Cave(&[
            B(&[0x44, 0x89, 0xAC, 0x24, 8, 1, 0, 0, 0x41, 0xC7, 0x47, 0x24, 0x80, 0xFE, 0x0F, 0]), Jmp(0x4cd2e54),
        ]))],
    },
    Cheat {
        id: "easy_duties",
        label: "デューティをすぐ達成",
        hold: Hold::No,
        group: "",
        patches: &[
            // DutySlot.CheckForCompletion
            p(0x453378f, &[0x0F, 0x84, 0xFE, 0, 0, 0], NOP6),
            // StarPathEventDutyViewModel.get_IsClaimable: sete al → mov al,1
            p(0x6ea0591, &[0x0F, 0x94, 0xC0], Bytes(&[0xB0, 1, 0x90])),
            // StarPathEventWeeklyDutyViewModel.get_IsClaimable: sete → setbe
            p(0x6eba8d7, &[0x0F, 0x94, 0xC0], Bytes(&[0x0F, 0x96, 0xC0])),
            // CollectBattlePassTasksCurrency: TryUpdateClaimedState
            p(0x501b121, &[0x0F, 0x85, 0x89, 0, 0, 0], NOP6),
            // CollectStarPathFtueDutyCurrency.Response.ApplyThis
            p(0x494dd1d, &[0x75, 0x7D], NOP2),
        ],
    },
    Cheat {
        id: "claim_achievements",
        label: "実績の報酬をすべて受け取れる",
        hold: Hold::No,
        group: "",
        patches: &[
            // AchievementData.GetRewardsToClaim: jg → jmp
            p(0x4522ad7, &[0x7F, 0x08], Bytes(&[0xEB, 0x08])),
            // 同 b__151_0: 進捗が足りなければ [rdi+64h] と [rdi+80h] を必要数にして続行
            p(
                0x45267fd,
                &[0x32, 0xC0, 0x48, 0x8B, 0x5C, 0x24, 0x30, 0x48, 0x83, 0xC4, 0x20, 0x5F, 0xC3],
                Bytes(&[0x89, 0x47, 0x64, 0x89, 0x87, 0x80, 0, 0, 0, 0x90, 0x90, 0x90, 0x90]),
            ),
        ],
    },
    Cheat {
        id: "show_all_recipes",
        label: "クラフトのレシピをすべて表示",
        hold: Hold::No,
        group: "",
        // ProfilePlayer.GetAvailableCraftingRecipesInfo: IsAvailable の判定
        patches: &[p(0x4cd9beb, &[0x0F, 0x84, 0xBF, 0xFE, 0xFF, 0xFF], NOP6)],
    },
    Cheat {
        id: "easy_fishing",
        label: "釣りがすぐ成功する",
        hold: Hold::No,
        group: "",
        // FishingMiniGame.OnMinigameEnterTriggerZone:
        // [rdi+C8h] の FireOnFinishedSuccess() と FireOnMinigameFinished(0) を呼んで戻る
        patches: &[p(
            0x14ce95e,
            &[0x48, 0x8B, 0x89, 0xD0, 0x00, 0x00, 0x00, 0x48, 0x85, 0xC9, 0x0F, 0x84, 0x39, 0x01, 0x00, 0x00, 0x8B, 0x50, 0x20, 0x45, 0x33, 0xC0, 0xE8, 0xE7, 0x7B, 0x00, 0x00, 0x48, 0x8B, 0x9F, 0xD8, 0x00, 0x00, 0x00, 0x48, 0x85],
            Bytes(&[0x48, 0x8B, 0x8F, 0xC8, 0x00, 0x00, 0x00, 0x31, 0xD2, 0xE8, 0x04, 0x6B, 0x00, 0x00, 0x48, 0x8B, 0x8F, 0xC8, 0x00, 0x00, 0x00, 0x31, 0xD2, 0x45, 0x31, 0xC0, 0xE8, 0xA3, 0x69, 0x00, 0x00, 0xE9, 0x15, 0x01, 0x00, 0x00]),
        )],
    },
    Cheat {
        id: "fix_mission_rewards",
        label: "受け取れないミッション報酬を受け取る",
        hold: Hold::No,
        group: "",
        // Profile.InternalTryToAddItems: CanAddItem の判定
        patches: &[p(0x4d623d7, &[0x0F, 0x84, 0xF1, 0x01, 0x00, 0x00], NOP6)],
    },
    Cheat {
        id: "sell_to_trash",
        label: "売却箱をゴミ箱にする (何でも捨てられる・収入なし)",
        hold: Hold::No,
        group: "",
        patches: &[
            // ShopSellItems.CannotSell → false
            p(0x48279d0, &[0x48, 0x89, 0x5C], Bytes(&[0x31, 0xC0, 0xC3])),
            // Request.ValidateThis: 売値がなくても通す
            p(0x4829514, &[0x0F, 0x85, 0xB6, 0xFE, 0xFF, 0xFF], Bytes(&[0xE9, 0xB7, 0xFE, 0xFF, 0xFF, 0x90])),
            // Response.ApplyThis: 同上
            p(0x482ade5, &[0x0F, 0x84, 0x6F, 0x03, 0x00, 0x00], NOP6),
            // Response.ApplyThis: AddCurrency → 0
            p(0x482b5c3, &[0xE8, 0xA8, 0x74, 0x4B, 0x00], EAX_0),
        ],
    },
    Cheat {
        id: "offline_star_path",
        label: "オフラインでもスターパスを表示",
        hold: Hold::No,
        group: "",
        // EventsViewModel.LoadEvents: オンライン判定
        patches: &[
            p(0x6e8200b, &[0x0F, 0x84, 0x4D, 0x01, 0x00, 0x00], NOP6),
            p(0x6e82188, &[0x0F, 0x84, 0xC0, 0x02, 0x00, 0x00], NOP6),
        ],
    },
    Cheat {
        id: "skip_menu_steps",
        label: "デザインチャレンジ・メニュー操作の手順を完了 (追跡時)",
        hold: Hold::No,
        group: "",
        // MissionManager.OnTrackedMissionChanged (rbx = this、rdx = TrackedActivity):
        // 追跡したミッションの現在の手順のうち、MenuAction (CFh) と DesignChallenge (8Ch) の達成判定を呼ぶ
        patches: &[
            p(0xc0deab, &[0xE8, 0x20, 0x50, 0xFF, 0xFF], Cave(&[
                B(&[
                    0x48, 0x83, 0xEC, 0x50, // sub rsp,50h
                    0x48, 0x89, 0x74, 0x24, 0x28, // rsi, rdi, rbp, r12, r13 を退避
                    0x48, 0x89, 0x7C, 0x24, 0x30,
                    0x48, 0x89, 0x6C, 0x24, 0x38,
                    0x4C, 0x89, 0x64, 0x24, 0x40,
                    0x4C, 0x89, 0x6C, 0x24, 0x48,
                    0x48, 0x85, 0xD2, // 追跡対象なし → done
                    0x0F, 0x84, 0x0F, 0x01, 0x00, 0x00, // → done
                    0x83, 0x7A, 0x20, 0x01, // cmp [rdx+20h],1 (ミッション以外 → done)
                    0x0F, 0x85, 0x05, 0x01, 0x00, 0x00, // → done
                    0x48, 0x8B, 0x42, 0x18, // mov rax,[rdx+18h] (TrackedMission)
                    0x48, 0x85, 0xC0,
                    0x0F, 0x84, 0xF8, 0x00, 0x00, 0x00, // → done
                    0x8B, 0x70, 0x18, // mov esi,[rax+18h] (missionId)
                    0x31, 0xC9,
                ]),
                Call(0xc02e10), // MissionManager.get_Profile
                B(&[
                    0x48, 0x85, 0xC0,
                    0x0F, 0x84, 0xE5, 0x00, 0x00, 0x00, // → done
                    0x48, 0x8B, 0x48, 0x30, // mov rcx,[rax+30h] (ProfileWorld)
                    0x48, 0x85, 0xC9,
                    0x0F, 0x84, 0xD8, 0x00, 0x00, 0x00, // → done
                    0x89, 0xF2, // mov edx,esi
                    0x45, 0x31, 0xC0,
                    0x45, 0x31, 0xC9,
                ]),
                Call(0x4d02ed0), // ProfileWorld.GetMissionSlot(item, null)
                B(&[
                    0x48, 0x85, 0xC0,
                    0x0F, 0x84, 0xC2, 0x00, 0x00, 0x00, // → done
                    0x48, 0x89, 0xC6, // mov rsi,rax (MissionSlot)
                    0x48, 0x89, 0xC1,
                    0x31, 0xD2,
                ]),
                Call(0x4481090), // MissionSlot.get_CurrentStep
                B(&[
                    0x48, 0x85, 0xC0,
                    0x0F, 0x84, 0xAC, 0x00, 0x00, 0x00, // → done
                    0x48, 0x8B, 0x78, 0x18, // mov rdi,[rax+18h] (subSteps)
                    0x48, 0x85, 0xFF,
                    0x0F, 0x84, 0x9F, 0x00, 0x00, 0x00, // → done
                    0x48, 0x8B, 0x7F, 0x10, // mov rdi,[rdi+10h]
                    0x48, 0x85, 0xFF,
                    0x0F, 0x84, 0x92, 0x00, 0x00, 0x00, // → done
                    0x31, 0xED, // xor ebp,ebp
                    // outer:
                    0x3B, 0x6F, 0x18, // cmp ebp,[rdi+18h]
                    0x0F, 0x8D, 0x87, 0x00, 0x00, 0x00, // → done
                    0x48, 0x8B, 0x47, 0x10,
                    0x4C, 0x8B, 0x64, 0xE8, 0x20, // mov r12,[rax+rbp*8+20h]
                    0xFF, 0xC5,
                    0x4D, 0x85, 0xE4,
                    0x74, 0xE7, // → outer
                    0x4D, 0x8B, 0x64, 0x24, 0x18, // mov r12,[r12+18h] (objectives)
                    0x4D, 0x85, 0xE4,
                    0x74, 0xDD, // → outer
                    0x4D, 0x8B, 0x64, 0x24, 0x10,
                    0x4D, 0x85, 0xE4,
                    0x74, 0xD3, // → outer
                    0x45, 0x31, 0xED, // xor r13d,r13d
                    // inner:
                    0x45, 0x3B, 0x6C, 0x24, 0x18, // cmp r13d,[r12+18h]
                    0x7D, 0xC9, // → outer
                    0x49, 0x8B, 0x44, 0x24, 0x10,
                    0x4A, 0x8B, 0x44, 0xE8, 0x20, // mov rax,[rax+r13*8+20h]
                    0x41, 0xFF, 0xC5,
                    0x48, 0x85, 0xC0,
                    0x74, 0xE7, // → inner
                    0x8B, 0x48, 0x28, // mov ecx,[rax+28h] (status は 1 か 2 だけ)
                    0xFF, 0xC9,
                    0x83, 0xF9, 0x01,
                    0x77, 0xDD, // → inner
                    0x48, 0x8B, 0x80, 0x80, 0x00, 0x00, 0x00, // mov rax,[rax+80h] (Data)
                    0x48, 0x85, 0xC0,
                    0x74, 0xD1, // → inner
                    0xBA, 0x0D, 0x00, 0x00, 0x00, // mov edx,0Dh
                    0x8B, 0x48, 0x48, // mov ecx,[rax+48h] (種類)
                    0x81, 0xF9, 0xCF, 0x00, 0x00, 0x00, // CFh MenuAction → 条件 0Dh
                    0x74, 0x0A, // → go
                    0xFF, 0xC2,
                    0x81, 0xF9, 0x8C, 0x00, 0x00, 0x00, // 8Ch DesignChallenge → 条件 0Eh (ForceSkipDesignChallenge)
                    0x75, 0xB7, // → inner
                    // go:
                    0x4C, 0x8B, 0x48, 0x30, // mov r9,[rax+30h] (stepName)
                    0x49, 0x89, 0xF0,
                    0x48, 0x89, 0xD9,
                    0x48, 0x83, 0x64, 0x24, 0x20, 0x00, // and qword [rsp+20h],0
                ]),
                Call(0xc12ff0), // MissionManager.CheckForAdvanceStep
                B(&[
                    0xEB, 0xA0, // → inner
                    // done:
                    0x48, 0x8B, 0x74, 0x24, 0x28, // 復元
                    0x48, 0x8B, 0x7C, 0x24, 0x30,
                    0x48, 0x8B, 0x6C, 0x24, 0x38,
                    0x4C, 0x8B, 0x64, 0x24, 0x40,
                    0x4C, 0x8B, 0x6C, 0x24, 0x48,
                    0x48, 0x83, 0xC4, 0x50,
                    0x31, 0xC9,
                ]),
                Call(0xc02ed0), // 元の命令
                Jmp(0xc0deb0),
            ])),
        ],
    },
    Cheat {
        id: "move_speed",
        label: "移動速度2倍 (RB / B を押している間)",
        hold: Hold::RbB,
        group: "",
        patches: &[
            // ControlSchemesUtil.GetDesiredVelocity の出口: [rdi] の3成分を2倍
            p(0x16744d8, &[0x48, 0x8B, 0x9C, 0x24, 0xA0, 0x00, 0x00, 0x00], Cave(&[
                B(&[
                    0xF3, 0x0F, 0x10, 0x47, 0x08, 0xF3, 0x0F, 0x58, 0xC0, 0xF3, 0x0F, 0x11, 0x47, 0x08,
                    0xF2, 0x0F, 0x10, 0x07, 0x0F, 0x58, 0xC0, 0xF2, 0x0F, 0x11, 0x07,
                    0x48, 0x8B, 0x9C, 0x24, 0xA0, 0, 0, 0, // 元の命令
                ]),
                Jmp(0x16744e0),
            ])),
            // UnderwaterSwimmingControl.MoveAvatar: GetDesiredVelocity の戻り値 [rax] を2倍
            p(0x16c8b54, &[0xF2, 0x0F, 0x10, 0x00, 0xF2, 0x0F, 0x11, 0x84, 0x24, 0x80, 0x00, 0x00, 0x00], Cave(&[
                B(&[
                    0xF3, 0x0F, 0x10, 0x40, 0x08, 0xF3, 0x0F, 0x58, 0xC0, 0xF3, 0x0F, 0x11, 0x40, 0x08,
                    0xF2, 0x0F, 0x10, 0x00, 0x0F, 0x58, 0xC0,
                    0xF2, 0x0F, 0x11, 0x84, 0x24, 0x80, 0, 0, 0, // movsd [rsp+80h],xmm0
                ]),
                Jmp(0x16c8b61),
            ])),
        ],
    },
    Cheat {
        id: "pickup_max",
        label: "1個拾うと最大スタックまで増える (RB / B を押している間)",
        hold: Hold::RbB,
        group: "",
        // ContainerInventory.AddItem: 追加数 = スタック上限、追加後の残り = 0
        patches: &[
            p(0x4336e70, &[0x89, 0x84, 0x24, 0x98, 0x00, 0x00, 0x00], Cave(&[
                B(&[0x89, 0xC6, 0x89, 0x84, 0x24, 0x98, 0, 0, 0]), // mov esi,eax ; 元の命令
                Jmp(0x4336e77),
            ])),
            p(0x4336f60, &[0x2B, 0xF5], Bytes(&[0x31, 0xF6])),
        ],
    },
    Cheat {
        id: "grid_keep",
        label: "無効な位置の家具を読み込み時に消さない",
        hold: Hold::No,
        group: "",
        // Grid.InitAndUpdate: IsAreaValidFor の結果によらず残す
        patches: &[
            p(0x44d7ec3, &[0x75, 0x41], Bytes(&[0xEB, 0x41])),
        ],
    },
    Cheat {
        id: "free_edit",
        label: "家具を自由に配置 (重なり・個数の制限なし)",
        hold: Hold::No,
        group: "",
        patches: &[
            // CanClear: 建物や家具を「片付けられる障害物」として扱わない
            p(0xe3c9d1, &[0xB0, 0x01], Bytes(&[0x30, 0xC0])),
            p(0xe3cad2, &[0x0F, 0x94, 0xC0], Bytes(&[0x30, 0xC0, 0x90])),
            // IsItemValidInThisScene
            p(0xe55c70, &[0x48, 0x89, 0x5C, 0x24, 0x08], Bytes(&[0xB0, 0x01, 0xC3, 0x90, 0x90])),
            // CanRemoveObject: 種類 0Bh 以外は外せる
            p(0xe4aa53, &[0x41, 0x83, 0xB8, 0xE4, 0x00, 0x00, 0x00, 0x00], Bytes(&[0xE9, 0x4D, 0xFF, 0xFF, 0xFF, 0x90, 0x90, 0x90])),
            // CanMoveItem: 種類 0Bh 以外は動かせる
            p(0xe4c3f5, &[0x83, 0xF8, 0x03, 0x0F, 0x85, 0x98, 0x00, 0x00, 0x00, 0x41, 0x83], Bytes(&[0x83, 0xF8, 0x0B, 0x0F, 0x95, 0xC0, 0xE9, 0x8B, 0x00, 0x00, 0x00])),
            // IsValidMove
            p(0xe4cfc1, &[0x32, 0xC0], Bytes(&[0xB0, 0x01])),
            p(0xe4d035, &[0xEB, 0x8C], Bytes(&[0xEB, 0x8A])),
            // CanRotateSelectedObject
            p(0xe4dbc6, &[0x75, 0x0F], Bytes(&[0xEB, 0x0F])),
            // CanSelectObject: CanSelectItem への末尾ジャンプを call にして、戻り先で呼び出し元を判別できるようにする
            p(0xe5118f, &[0x45, 0x33, 0xC0, 0x8B, 0xD3, 0x48, 0x8B, 0xCF, 0x48, 0x8B, 0x5C, 0x24, 0x30, 0x48, 0x83, 0xC4, 0x20, 0x5F, 0xE9, 0x0A, 0x00, 0x00, 0x00], Bytes(&[0x45, 0x33, 0xC0, 0x8B, 0xD3, 0x48, 0x8B, 0xCF, 0xE8, 0x14, 0x00, 0x00, 0x00, 0x48, 0x8B, 0x5C, 0x24, 0x30, 0xEB, 0xA4, 0x90, 0x90, 0x90])),
            // CanSelectItem: CanSelectObject から呼ばれたときは、アイテム選択中でも選べる
            p(0xe512ac, &[0x0F, 0x85, 0x73, 0x02, 0x00, 0x00], Cave(&[
                B(&[0x74, 17, 0x48, 0xB8]), Abs(0xe5119c), // je select ; mov rax,戻り先
                B(&[0x48, 0x39, 0x44, 0x24, 0x48, 0x75, 5]), // cmp [rsp+48h],rax ; jne reject
                Jmp(0xe512b2), // select
                Jmp(0xe51525), // reject
            ])),
            // CanAdd: 個数の上限
            p(0xead6c1, &[0x7E, 0x48], Bytes(&[0xEB, 0x48])),
            p(0xead73e, &[0x7E, 0x48], Bytes(&[0xEB, 0x48])),
            p(0xead824, &[0x7E, 0xCA], Bytes(&[0xEB, 0xCA])),
            // IsAreaValidForWithClearing / IsAreaValidFor: どこでも有効な場所とみなす
            p(0x450b7d0, &[0x48, 0x89, 0x6C, 0x24, 0x18], Bytes(&[0xB0, 0x01, 0xC3, 0x90, 0x90])),
            p(0x450c7c0, &[0x48, 0x89, 0x6C, 0x24, 0x10], Bytes(&[0xB0, 0x01, 0xC3, 0x90, 0x90])),
            p(0x450c8a0, &[0x4C, 0x89, 0x4C, 0x24, 0x20], Bytes(&[0xB0, 0x01, 0xC3, 0x90, 0x90])),
            // ClearConflictedObjects: 重なった物を片付けずに残す
            p(0x450bf5b, &[0x0F, 0x84, 0x7B, 0x01, 0x00, 0x00], Bytes(&[0xE9, 0x80, 0xFF, 0xFF, 0xFF, 0x90])),
            p(0x450c276, &[0x0F, 0x84, 0x74, 0xFF, 0xFF, 0xFF], Bytes(&[0xE9, 0x75, 0xFF, 0xFF, 0xFF, 0x90])),
            // SwitchGridObjectGrid: 別の場所への移動
            p(0x45b96ff, &[0x0F, 0x84, 0x2B, 0x02, 0x00, 0x00], NOP6),
            p(0x45bb145, &[0x0F, 0x84, 0x19, 0x09, 0x00, 0x00], NOP6),
            // PlaceOnGrid: 個数の上限
            p(0x49e2c35, &[0x74, 0x0A], Bytes(&[0xEB, 0x0A])),
            p(0x49e427c, &[0x74, 0x07], Bytes(&[0xEB, 0x07])),
            // PlaceLandscapingItem: 所持・区画の解放・個数の上限
            p(0x50c4302, &[0x0F, 0x84, 0xC1, 0x06, 0x00, 0x00], NOP6),
            p(0x50c4362, &[0x0F, 0x84, 0x54, 0x06, 0x00, 0x00], NOP6),
            p(0x50c4430, &[0x74, 0x32], Bytes(&[0xEB, 0x32])),
        ],
    },
    fish!("fish_normal", "ノーマル", 1),
    fish!("fish_uncommon", "アンコモン", 2),
    fish!("fish_rare", "レア", 3),
    board!("board_6", "6", 6),
    board!("board_12", "12", 12),
    board!("board_15", "15", 15),
    board!("board_18", "18", 18),
    board!("board_21", "21", 21),
    board!("board_50", "50", 50),
    weather!("weather_clear", "晴れ", "ClearSkies"),
    weather!("weather_light_cloud", "薄曇り", "LightCloud"),
    weather!("weather_heavy_cloud", "曇り", "HeavyCloud"),
    weather!("weather_light_wind", "そよ風", "LightWind"),
    weather!("weather_light_rain", "小雨", "LightRain"),
    weather!("weather_heavy_rain", "大雨", "HeavyRain"),
    weather!("weather_storm", "嵐", "Storm"),
    weather!("weather_fog", "霧", "Fog"),
    weather!("weather_curse", "呪い", "Curse"),
    weather!("weather_here_and_there", "HereAndThere", "HereAndThere"),
    weather!("weather_snow_storm", "吹雪", "SnowStorm"),
    get_all!("get_clothing", "服", 5, 50000000, 60000000),
    get_all!("get_avatar", "滑空・ポーズ", 7, 70000000, 80000000),
    get_all!("get_makeup", "メイク", 14, 140000000, 150000000),
    get_all!("get_tool", "道具・小物", 11, 110000000, 120000000),
    get_all!(fill "get_furniture", "家具 999個", 4, 40000000, 50000000),
    get_all!("get_trimming", "壁紙・床", 16, 160000000, 170000000),
    get_all!("get_house", "家の外観", 2, 20500000, 20600000),
    get_all!("get_environment", "空の演出", 6, 60000000, 70000000),
    get_all!("get_companion", "ペット", 12, 120000000, 120100000),
    get_all!("get_sidekick", "冒険仲間", 1, 10000049, 10000051),
    get_all!("get_mount", "乗り物", 12, 120300000, 120400000),
    get_all!("get_mount_gear", "乗り物の装備", 21, 210000000, 220000000),
    get_all!("get_skin", "スキン", 17, 170000000, 180000000),
    get_all!("get_motif", "モチーフ", 10, 100000000, 110000000),
    get_all!("get_photo", "フォトフレーム", 19, 190000000, 200000000),
    get_all!("get_recipe", "レシピ", 205, 2050000000, 2060000000),
    get_all!("get_memory", "思い出", 13, 130000000, 140000000,
        // DebugAddItem.GetItemState: 欠片を消費アイテムに変えない
        p(0x4655f6e, &[0x0F, 0x84, 0xE2, 0x00, 0x00, 0x00], Bytes(&[0xE9, 0xE3, 0x00, 0x00, 0x00, 0x90])),
        // ProfilePlayer.AddMemoryShard: 取得済みの欠片でも続け、全部の欠片を一度に埋める
        p(0x4cdba27, &[0x75, 0x77], NOP2),
        p(0x4cdba46, &[0x0B, 0xC6, 0x44, 0x8B, 0xC0], Cave(&[
            B(&[0x31, 0xC9]), //                          xor ecx,ecx
            Call(0x426e1c0), //                           ItemDatabase.get_Instance
            B(&[
                0x48, 0x85, 0xC0, 0x74, 37, //            null → skip
                0x48, 0x89, 0xC1, 0x89, 0xFA, 0x45, 0x31, 0xC0, // GetItemData(db, edi)
            ]),
            Call(0x426c3a0),
            B(&[
                0x48, 0x85, 0xC0, 0x74, 19, //            null → skip
                0xB9, 32, 0, 0, 0, 0x2B, 0x48, 0x68, //   ecx = 32 - [rax+68h] (numberOfShards)
                0x41, 0xB8, 0xFF, 0xFF, 0xFF, 0xFF, //    r8d = FFFFFFFFh >> cl
                0x41, 0xD3, 0xE8, 0xEB, 3, //             → end
                0x41, 0x89, 0xF0, //                      skip: 今回の欠片だけ
            ]),
            Jmp(0x4cdba4b),
        ]))),
];
