# gpui-98

[English](README.md) | [日本語](README.ja.md) | **한국어**

「그 시절의 창을, 그대로 Rust로.」

[GPUI](https://gpui.rs)용 Windows 98 UI 키트입니다. 픽셀 단위 베벨,
클래식 컨트롤, 그리고 당시 시스템 색상 스킴을 그대로 재현해 Rust
데스크톱 앱을 그 모습 그대로 쉽게 만들 수 있게 합니다.

![탐색기 샘플 (Windows 실기)](captures/explorer-details-windows.png)

GPUI Kit가 세련된 모던 디자인 시스템이라면 gpui-98은 정반대입니다.
은색 `#c0c0c0`, 남색 제목 그라데이션, 1px 베벨, 점선 포커스 사각형,
칸으로 나뉜 진행 표시줄, 그리고 어디에도 호버 광택은 없습니다.
GPUI Kit의 스타일 없는 `gpui-base` 프리미티브 위에 구축하고 겉모습
전체를 직접 그립니다. Microsoft 에셋은 전혀 포함하지 않으며, 아이콘은
모두 같은 형태로 다시 그린 자체 픽셀 아트입니다.

![컴포넌트 갤러리 (Windows 실기)](captures/gallery-windows.png)

## 상태

초기 단계(0.1)이지만 컨트롤 인벤토리는 완성됐습니다. 아래 클래식
컨트롤은 모두 구현돼 있고, 컨트롤별 비고와 알려진 제한은
[docs/controls.md](docs/controls.md)에 있습니다. 치수와 그 출처는
[docs/metrics.md](docs/metrics.md), 탐색기 샘플을 실제 Windows 98
탐색기와 대조한 감사 결과는
[docs/explorer-fidelity.md](docs/explorer-fidelity.md), 폰트 재현에
대해(무엇이 동일할 수 있고 무엇이 안 되는지, 그 이유까지)는
[docs/font.md](docs/font.md)에 정리했습니다.

- **표준 컨트롤**: 창 크롬, 메뉴바 + 컨텍스트 메뉴, 툴바, 버튼,
  체크박스(3상태 포함), 라디오 버튼, 그룹박스, 라벨, 텍스트
  박스(한 줄/여러 줄/비밀번호), 편집 가능한 콤보박스, 리스트박스,
  탭 컨트롤, 진행 표시줄(칸/부드러운), 상태바, 스크롤바, 툴팁,
  아이콘/픽처박스.
- **공통 컨트롤(comctl32)**: TreeView, ListView(큰 아이콘/작은
  아이콘/목록/자세히) + 헤더, TrackBar, UpDown, Rebar, HotKey,
  Animation, DateTimePicker, MonthCal, IPAddress, Pager, ComboBoxEx.
- **확장 컨트롤**: SplitButton / DropDownButton, Expander,
  ToggleButton / ToggleSwitch, AutoCompleteBox, SplitView / GridSplitter,
  Carousel, DataGrid, ColorPicker, Dock 패널, PropertyGrid, Shape,
  Timer.
- **대화상자**: MessageBox, InputBox, 정보, 글꼴, 색상, 파일
  열기/저장, 찾기/바꾸기, 인쇄, 페이지 설정, 폴더 찾아보기.
- **셸**(`shell` 피처): 바탕화면, 작업 표시줄, 시작 메뉴, 트레이 +
  시계, MDI 클라이언트/자식 창.
- **색상 스킴**: 클래식 14종 전부 — Classic, Standard, Brick, Wheat,
  Marine, Sprouce, Plum, Rose, Storm, Desert, Eggplant,
  StarsAndStripes, Pumpkin, Maple — Win32 `SystemColors` 토큰 이름
  그대로, 스킴 표와 픽셀 단위로 대조 검증했습니다.

![색상 스킴 14종](captures/batch-f-schemes.png)

## 사용법

아직 crates.io에는 올리지 않았습니다. git으로 의존하세요.

```toml
[dependencies]
gpui-98 = { git = "https://github.com/Samek86/gpui-98" }
```

```rust
use gpui_98::prelude::*;

struct Hello;

impl Render for Hello {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let scheme = Scheme::CLASSIC;
        ClassicWindow::new("메모장", scheme)
            .child(Button::new("ok", "&OK", scheme).default(true))
    }
}

fn main() {
    gpui_98::application().run(|cx| {
        gpui_98::init(cx);
        gpui_98::open_window("메모장", cx, |_, cx| cx.new(|_| Hello)).detach();
    });
}
```

라벨에는 Win32 액세스 키 표기를 쓸 수 있습니다. `"파일(&F)"`나
`"&File"`이라고 쓰면 키 문자에 자동으로 밑줄이 그어집니다.

### 샘플

```sh
cargo run --example gallery                  # 모든 컨트롤을 페이지로
cargo run --example explorer -- [start-dir]  # 실사용 탐색기
cargo run --example minesweeper              # 플레이 가능한 지뢰찾기
cargo run --example notepad -- [file]        # 실사용 메모장
cargo run --example desktop                  # 바탕화면 셸 데모
```

갤러리는 인벤토리 전체(코어, comctl32, 확장, 대화상자, 셸, 스킴,
날짜 컨트롤)를 페이지 단위로 보여줍니다. 탐색기 샘플은 트리, 네 가지
보기 모드, 주소창, 히스토리, 컨텍스트 메뉴를 갖춘 실사용 파일
브라우저입니다. 복사/잘라내기/붙여넣기(Ctrl+C/X/V), 인라인 이름
변경(F2), 새 폴더, 확인 후 휴지통 삭제, 트리/목록 폴더로의 드래그
앤 드롭(이동, Ctrl이면 복사)이 실제 파일에 동작합니다.
지뢰찾기는 LED 카운터, 스마일 버튼, 3단계 난이도, 깃발/? 표시,
양쪽 클릭, 첫 클릭 안전까지 실제로 플레이할 수 있습니다.
메모장은 클래식 파일 다이얼로그로 실제 파일을 열고 저장하며,
찾기/바꾸기, 줄바꿈, 행/열 상태바, 폰트 다이얼로그 적용까지
동작합니다. 바탕화면 데모는 청록 데스크톱 아이콘, 시작 메뉴와
시계가 있는 작업 표시줄, 드래그 가능한 미니 창으로 셸 부품을
조합한 것입니다. 샘플 UI는 위 스크린샷처럼 일본어입니다.

![바탕화면 셸 데모](captures/desktop.png)

![지뢰찾기 샘플](captures/minesweeper.png)

### 텍스트 렌더링

기본값은 클래식 폰트 스택(Tahoma, 그다음 MS UI Gothic / 굴림, 11px)
위에 그레이스케일 안티앨리어싱으로 그립니다. 비슷한 글자 모양에
부드러운 가장자리, 서브픽셀 색번짐은 없습니다. 이는 어디까지나
「비슷한 폰트」 근사이지 당시 비트맵 질감 그 자체는 아닙니다. 라틴
문자는 MS Sans Serif가 아닌 Tahoma이고, Microsoft 폰트는 이름으로
참조만 할 뿐 동봉하지 않습니다.

정확한 1비트 앨리어싱(비트맵) 질감은 명시적인 옵트인입니다.
`aliased-text` 피처와 `gpui_98::init_aliased`를 사용합니다(갤러리는
`--features aliased-text`와 `GPUI98_ALIASED=1`). 이를 위해서는 GPUI에
작은 패치가 필요합니다(`patches/gpui-aliased-text.patch`, 이 레포
자체의 빌드용으로 `vendor/gpui`에 동봉). 여기에 선언한 패치는 하위
크레이트로 전파되지 않으므로, `aliased-text`를 쓰는 앱은 자기
워크스페이스의 `Cargo.toml`에 같은 `[patch.crates-io]` 항목을 추가해야
합니다. 패치가 없으면 피처는 컴파일되지 않으며, 이는 의도한
동작입니다. 자세한 분석과 하위용 스니펫은
[docs/font.md](docs/font.md)를 보세요.

## 디자인 규칙

- 베벨은 변마다 칠하는 1px 사각형입니다. 블러 없음, 둥근 모서리
  없음(탭과 라디오 버튼 제외), 그림자 없음.
- 푸시 버튼에는 호버 상태가 없습니다. 툴바와 메뉴 항목만 당시와 같은
  얇은 돌출 베벨을 호버 때 보여줍니다.
- UI 스케일링은 정수배만(1x/2x/3x)이라 HiDPI에서도 1px 선이 흐려지지
  않습니다.
- 색상 토큰은 Win32 `SystemColors` 이름을 그대로 씁니다. 스킴은
  Windows가 쓰던 표 그 자체입니다.

## 제한 사항

- 폰트는 기본값에서 비슷할 뿐 동일하지 않습니다(위 참조). 1비트
  질감은 옵트인이며 워크스페이스 쪽에 GPUI 패치가 필요합니다.
- 일부 컨트롤은 의도적으로 부분적입니다(예: Header 열 드래그 크기
  조절 없음, Dock 드래그 재도킹 없음, MDI 최소화/최대화는 콜백만).
  각각 [docs/controls.md](docs/controls.md)에 적어 두었습니다.
- 탐색기 샘플은 실제 파일 조작을 하지만 실행 취소, 다중 선택,
  바로가기 만들기는 없습니다. 파일 클립보드는 내부 우선이며, OS 파일
  관리자에서 복사한 파일은 GPUI가 읽을 수 있는 환경에서는 붙여넣을
  수 있습니다(Windows CF_HDROP 읽기 동작). 다만 GPUI의 Windows
  클립보드는 쓸 때 파일 경로를 무시하므로, 샘플에서 탐색기로의
  복사는 Windows에서 아직 되지 않습니다.

## 크레딧

BAndysc의 [Classic.Avalonia](https://github.com/BAndysc/Classic.Avalonia)와
[AvaloniaVisualBasic6](https://github.com/BAndysc/AvaloniaVisualBasic6)
(MIT)에서 영감을 받았습니다. 감사합니다. 스킴 값과 보더 스타일
인벤토리는 그곳에서 가져왔습니다. 베벨 변 순서는 WPF Classic 테마
(MIT, .NET Foundation)를 따릅니다. `vendor/gpui`는 gpui 0.3.0
크레이트를 줄이고 패치한 복사본입니다(Zed Industries, Apache-2.0.
`vendor/README.md` 참조). Microsoft와는 무관합니다.

## 라이선스

MIT OR Apache-2.0(`LICENSE-MIT` / `LICENSE-APACHE` 참조).
`vendor/gpui`는 자체 라이선스 파일 아래 Apache-2.0으로 남습니다.
