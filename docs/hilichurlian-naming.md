# MITA 丘丘语命名说明

MITA 的语言层名字按丘丘语本义、隐喻和复合词构造。丘丘语没有计算机/数学词汇，因此：

- **本义优先**：`da/nye`、`unu/du`、`lawa`（头/王）、`kucha`（小/剩余）、`shato`（相似）、`aba/unta`（前/后）、`beru`（说）、`mosi`（吃）、`valo`（告别）、`mito`（知道）。
- **隐喻其次**：`plata`（盾）→ quote，`mosi`（吃）→ reduce，`valo`（告别）→ filter。
- **复合词最后**：`untasi`（after-thing）→ last，`elekasi`（at-thing）→ position，`tigakundala`（拆开一捆）→ flatten。
- **系统层保留英文**：`sys_*`、`net_*`、`http_*`、数学/字符串底层内建、`mite` FFI。丘丘语没有对应概念，硬造词会降低可读性。
- **类型提示用机器方言**：类型是编译器概念，但 MITA 的 surface 仍用丘丘语词根/复合词：`sama`（萨满/辨识）做类型提示，`mani`、`sadaberu` 等做类型标签。它们不是官方丘丘语，属于 MITA 的机器方言。

## 核心

| 概念 | 名字 | 说明 |
|---|---|---|
| lambda | `muhe` | want/desire，函数作为“愿望” |
| defun | `sada` | solidify，把名字做实 |
| let | `zido` | here，绑定在此 |
| if | `ka` | exist? |
| cond | `dala` | which? |
| progn | `in` | in sequence |
| setq | `movo` | move，把值移进变量 |
| quote | `plata` | shield，保护表达式不被求值 |
| cons | `upa` | combine/gather |
| car | `lawa` | king/head |
| cdr | `kucha` | small/rest |
| + | `celi` | heat/fire，升温 |
| - | `lata` | ice/cold，降温 |
| * | `kuzi` | strengthen/grow |
| / | `gusha` | share/divide vegetables |
| == / != | `shato` / `nyeshato` | similar / not similar |
| < / > | `aba` / `unta` | before / after |
| <= / >= | `abashato` / `untashato` | |
| not | `biat` | hate/negate |
| print | `beru` | speak |
| funcall | `muhemovo` | `muhe`（愿望/函数）+ `movo`（移动/执行），执行一个函数值 |
| quasiquote | `platashato` | `plata`（盾/引用）+ `shato`（相似），相似引用 |
| unquote | `nyeplata` | `nye`（不）+ `plata`（盾），打开引用 |
| unquote-splicing | `nyeplatatomo` | `nyeplata` + `tomo`（join），打开并拼接 |
| letrec | `zidokuzi` | `zido`（let）+ `kuzi`（grow），递归生长绑定 |
| let-values | `zidotiga` | `zido`（let）+ `tiga`（bundle），并行绑定一捆值 |
| let*-values | `zidotigakucha` | `zidotiga` + `kucha`（rest），按顺序绑定，后面的子句能看到前面的绑定 |
| define-values | `sadatiga` | `sada`（solidify）+ `tiga`（bundle），把一捆值固化成顶层名字 |
| while | `domusi` | `domu`（dance/turn）+ `si`（thing），循环/反复 |
| do loop | `zidodomu` | `zido`（let）+ `domu`（dance/turn），带绑定的循环 |
| for-each | `tigadomu` | `tiga`（bundle）+ `domu`（dance），遍历一捆 |
| sort | `tigadada` | `tiga`（bundle）+ `dada`（good），把一捆排好 |
| hash table | `mitotiga` | `mito`（know）+ `tiga`（bundle），可按名字知道的一捆 |
| hash table? | `mitotigasi` | `mitotiga` + `si`（thing） |
| hash set! / ref / has-key? | `mitotigamovo` / `mitotigamito` / `mitotigamitosi` | `mitotiga` + move/know |
| hash delete! / count | `mitotigaika` / `mitotigamani` | remove / count |
| hash keys / values | `mitotigalawa` / `mitotigakucha` | head/rest of the bundle |
| hash → alist | `mitotigatiga` | `mitotiga` + `tiga`（bundle） |
| alist → hash | `tigamito` | `tiga`（bundle）+ `mito`（know） |
| assert equal | `mitodada` | `mito`（know）+ `dada`（good），确认相等 |
| run tests | `dadasada` | `dada`（good）+ `sada`（solidify），固化测试结果 |
| optional params | `&kucha` | `kucha`（small/remaining），可省略的尾参数 |
| rest params | `&tiga` | `tiga`（bundle），把剩余参数捆起来 |
| keyword params | `&sama` | `sama`（classify），按名字分类的参数（预留） |
| GC collect | `pupu` | 清理/收走无用之物 |
| GC count | `pupumani` | `pupu` + `mani`（手/数） |
| GC start | `pupumovo` | `pupu` + `movo`（移动） |
| GC step | `pupueleka` | `pupu` + `eleka`（现在/推进） |
| GC finish | `pupusada` | `pupu` + `sada`（做实） |
| parallel GC | `pupukuzi` | `pupu` + `kuzi`（增强/并行） |
| background GC | `pupudomu` | `pupu` + `domu`（dance/继续跑），后台标记 |
| case | `dalasi` | `dala`（which）+ `si`（thing），which-thing |
| CLI run | `domu` | dance/turn，执行 |
| CLI build | `sada` | solidify，把源码固化成原生程序 |
| CLI formatter | `dada` | good，整理好 |
| CLI package manager | `tiga` | bundle，包的集合 |
| package init | `zido` | here，建立在这里 |
| package install | `tomo` | join，把依赖接进来 |
| package run | `domu` | dance/turn，运行包 |
| package search | `mitosi` | `mito`（know）+ `si`（thing），查找包 |
| package publish | `valomovo` | `valo`（goodbye）+ `movo`（move），把包送出去 |
| pattern match | `tigadala` | `tiga`（bundle）+ `dala`（which），which-bundle |
| multi-list map | `sitomo` | `si`（thing/map）+ `tomo`（join），join maps |
| right fold | `mosiunta` | `mosi`（eat/fold）+ `unta`（after/right） |
| take while | `tigatakekasi` | `tiga` + `take` + `kasi`（when） |
| drop while | `tigadropkasi` | `tiga` + `drop` + `kasi`（when） |
| zip | `tigadu` | `tiga`（bundle）+ `du`（two），pairs |
| range | `manitiga` | `mani`（number）+ `tiga`（bundle） |
| map non-nil | `tigamaplawa` | `tiga` + `map` + `lawa`（head） |
| string map | `sadaberusi` | `sadaberu`（string）+ `si`（map） |
| string for-each | `sadaberudomu` | `sadaberu` + `domu`（dance/iterate） |
| guard | `platasi` | `plata`（shield）+ `si`（thing），保护者 |
| handler-case | `platamuhe` | `plata`（shield）+ `muhe`（function），用函数保护 |
| invoke-restart | `untamovo` | `unta`（after/back）+ `movo`（move），把控制移回重启点 |
| restart-case | `untamovodala` | `untamovo` + `dala`（which），选择一个重启点 |
| case-lambda | `muhedala` | `muhe`（function）+ `dala`（which），按参数个数选择函数体 |
| block | `untazido` | `unta`（after/back）+ `zido`（bind），可返回的命名边界；用 `untamovo` 返回 |
| unwind-protect | `plataunta` | `plata`（shield）+ `unta`（after），事后保护/清理 |
| raise | `upano` | 上方向/飞起，抛出 |
| module | `tigasada` | `tiga`（bundle）+ `sada`（solidify），固化的定义束 |
| import | `movoin` | `movo`（move）+ `in`（sequence），移入 |
| export | `valomovo` | `valo`（goodbye）+ `movo`（move），送出 |
| defmacro | `samasada` | `sama`（shaman）+ `sada`（solidify），萨满式固化/宏定义 |
| type hint / declaration | `sama` | 萨满/辨识；给编译器看，运行时擦除 |

### 类型标签（`sama`）

| 标签 | 类型 | 构造 |
|---|---|---|
| `mani` | number | 手/数/五；数数用手 |
| `sadaberu` | string | `sada`（做实）+ `beru`（说），固化的言语/文字 |
| `da` | bool | 真/好 |
| `unusi` | symbol / atom | 一物/原子 |
| `upa` | cons | 合起来 |
| `nya` | nil | 空 |
| `muhe` | closure | 愿望/函数 |
| `beru` | builtin | 说/做 |
| `todo` | any | 任一/或 |

旧英文关键字不再作为关键字或别名；语言 surface 只接受上表的丘丘语名字。

`sama` 有两种形状：

```lisp
(sama mani (celi 1 2))            ; 表达式提示：=> 3
(sama ((mani n) (sadaberu s)))    ; 声明：=> nya
```

类型标签只做编译期校验，不做运行时检查；`the`/`declare`/`number` 这类英文 surface 不再使用。`mani` 同时是预定义值五；作为标签时只按符号匹配，不会被求值。

## `odomu.mita`

| 概念 | 名字 | 说明 |
|---|---|---|
| list | `tiga` | 一捆木棍/石头 |
| length | `tigamani` | 用手/手指量一捆 |
| map | `si` | 对每个 thing 操作 |
| filter | `valo` | 对不符合的 say bye |
| reduce | `mosi` | 吃掉整个列表 |
| append | `tomo` | ally/join |
| reverse | `domu` | dance/turn |
| assoc | `mito` | know/查找 |
| member | `odomu` | friend/在不在 |
| last | `untasi` | after-thing |
| nth | `eleka` | now/at index |
| and | `kuzitomo` | strong-allies（`kuzi` 留给 `*`） |
| or | `todo` | yield |
| remove | `ika` | enemy |
| flatten | `tigakundala` | 拆开一捆 |
| null | `nyasi` | nothing-thing |
| consp | `upasi` | combined-thing |
| atom | `unusi` | one-thing |
| listp | `tigasi` | bundle-thing |
| find | `mitosi` | know-thing |
| position | `elekasi` | at-thing |
| count | `manisi` | hand-thing |
| copy list | `sadasi` | solid-thing |
| subseq | `kuchasi` | rest-thing |
| adjoin | `tomosi` | join-thing |
| union | `tomotomo` | join-join |
| intersection | `lawatomo` | head-join / common |
| set difference | `kundalasi` | take-thing |
| subst | `movosi` | move-thing |
| every | `tigatomo` | whole bundle |
| some | `tigakucha` | small bundle / at least one |
| when | `kasi` | if-thing |
| unless | `nyekasi` | not-if-thing |
| prog1 | `inusi` | sequence-one |
| prog2 | `indu` | sequence-two |

## 链式改名

以下名字在旧代码里同时存在，必须**同时替换**，不能顺序 `sed`：

```text
mita  -> muhe
muhe  -> sada
sada  -> tiga
tiga  -> tigamani
tido  -> zido
zido  -> untasi
plama -> movo
movo  -> lata
celida -> kuzi
kuzi  -> kuzitomo
```

例如旧 `(muhe ((f (mita ...))))` 变成 `(sada ((f (muhe ...))))`，不能先改 `mita` 再改 `muhe`。

## 复合词

复合词按“名词 + 动作/属性”拼接：

- `tiga`（一捆）+ `kundala`（拆/拿）= `tigakundala`（flatten）
- `tiga`（一捆）+ `mani`（手/量）= `tigamani`（length）
- `mito`（知道）+ `si`（thing）= `mitosi`（find）
- `eleka`（at/now）+ `si`（thing）= `elekasi`（position）
- `tomo`（join）+ `tomo`（join）= `tomotomo`（union）
- `in`（sequence）+ `usi`（one）= `inusi`（prog1）

## 已删除

- `tido`（旧 let）→ `zido`
- `plama`（旧 setq）→ `movo`
- `pupu`（旧 flatten）→ `tigakundala`；该词现重用于 GC 清理
- `celida`（旧 *）→ `kuzi`
- `movoda`（旧 /）→ `gusha`
- `null` / `consp` / `atom` → `nyasi` / `upasi` / `unusi`
- `make-hash-table` / `hash?` / `hash-set!` / `hash-ref` / `hash-has-key?` / `hash-delete!` / `hash-count` / `hash-keys` / `hash-values` → `mitotiga` / `mitotigasi` / `mitotigamovo` / `mitotigamito` / `mitotigamitosi` / `mitotigaika` / `mitotigamani` / `mitotigalawa` / `mitotigakucha`
- `eq` / `eql` → 直接使用 `shato`
- `receive` → `zidotiga`（并行多值绑定）；顺序版本用 `zidotigakucha`，顶层定义用 `sadatiga`
- `handler-case` → `platamuhe`（body 在前的 `platasi`）
- tree-only `list` / `apply` → 删除；`list` 用 `tiga`，`apply` 不再提供

## 保留英文

`sys_*`、`net_listen`、`net_accept`、`net_read`、`net_write`、`net_close`、`http_ok`、`http_not_found`、`url_decode`、`handle_connection`、`serve_loop`、`run_server`、`mite`、`values`/`call-with-values`/`values->list`/`list->values`，以及 `mod/abs/max/min/floor/ceiling/truncate/round/expt/random/sqrt/zerop/plusp/minusp/evenp/oddp/numberp`。

## 注意

- `sada` 现在是 defun，不再表示“符号/原子”；符号/原子在文档中叫 `unusi`。
- `nil` 与 `nya` 在相等判断中仍等价。
- `odomu/net.mita` / `odomu/http.mita` 的函数体也使用新语言 token，但公开函数名不变。
