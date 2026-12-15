# Personal Media Library

Source clarification — 2026-10-22 (`2e8db984`): Asset Like is distinct from Showcase Works, favourite performers, curated favourite characters and the collectible card album. Favourite characters may start as manual name entries and later link to Asset characters; they are not another Collection type. New cover-only media is excluded from Asset lists/counts/search/Home, while an existing Asset reused as a cover retains its ordinary lifecycle. Kakao binding configuration may select multiple series with part-relative numbering/ranges; Work, Volume and Edition identities remain distinct.

이미지와 영상 같은 파일을 수집·분류하고, 게임·만화·영화·AV 같은 작품을 다시 발견하고 감상하기 위한 개인 미디어 라이브러리다. 전시와 꾸미기는 라이브러리에 저장된 자료를 표현하는 방식이다.

## Language

**라이브러리 (Library)**:
사용자가 선택한 위치에 보관되는 자산, 작품, 분류 정보의 관리 단위다.
_Avoid_: 데이터베이스, 저장 폴더

**미디어 금고 (Media Vault)**:
라이브러리 내부에서 앱만 자산 파일의 경로와 생명주기를 변경하는 관리 방식이다. 사용자 폴더와 드래그해서 넣고 빼는 동작은 양쪽 원본을 유지하는 복사다.
_Avoid_: 일반 이미지 폴더, 파일 정리 폴더

**서고 (Archive)**:
A PC browser for linked external folders. It indexes files in place and stores its own tags and playback history. Disconnecting a root clears those records and leaves the source files intact. Import into the Media Vault is a separate action. The retired USB Private Vault is documented in [ADR 0039](docs/adr/0039-lakomics-encrypted-private-vault.md).

**자산 (Asset)**:
라이브러리가 관리하는 이미지, GIF, 영상, 오디오 등의 개별 파일이다. 작품에 연결될 수도 있고 독립적으로 존재할 수도 있다.
_Avoid_: 항목, 콘텐츠, 파일 아이템

**파생 미디어 (Media Derivative)**:
대표 썸네일, 탐색 프레임, 호환 재생본처럼 원본 자산에서 다시 만들 수 있는 감상 보조 자료다. 독립 자산이 아니며 원본 자산의 생명주기를 따른다.
_Avoid_: 캐시 자산, 변환된 원본, 별도 콘텐츠

**호환 재생본 (Playback Proxy)**:
원본 영상을 앱에서 직접 재생할 수 없을 때만 만드는 파생 미디어다. 원본을 대체하지 않으며 분류, 출처와 수집일은 항상 원본 자산에 속한다.
_Avoid_: 새 영상, 변환 원본, 내보내기 파일

**작품 (Work)**:
게임, 만화, 영화, AV 같은 감상 대상을 뜻하는 일상어다. Lakomics에서는 이 개념을 컬렉션으로 모델링하며 별도의 작품 엔티티를 두지 않는다.
_Avoid_: 콘텐츠, 미디어 (컬렉션의 구성 단위가 아님)

**분류 항목 (Classification Entry)**:
분류 트리에 나타나는 상위 분류, 작품 또는 태그다. 각 항목은 부모를 최대 하나만 가지며, 하위 항목에 속하면 모든 상위 항목에도 속한 것으로 본다.
_Avoid_: 저장 폴더, 분류 노드

**분류 폴더 (Classification Folder)**:
분류 항목을 폴더 트리처럼 다루는 사용자 인터페이스 표현이다. 자산의 실제 저장 위치를 바꾸지 않으며 자산의 직접 소속은 최대 하나다. 하위 폴더 자산이 상위 폴더에서도 보이는 것은 조회로 계산한다.
_Avoid_: 파일 폴더, 운영체제 폴더, 저장 위치

**앨범 (Album)**:
사용자가 만들고 원하는 자산을 직접 담는 계층형 목록이다. 한 자산은 여러 앨범에 속할 수 있지만 파일이나 자산 레코드는 복제하지 않는다. 자동 조건이나 일반 폴더 연동은 없다.
_Avoid_: 스마트 폴더, 분류 폴더, 컬렉션

**작가 (Artist)**:
The person behind assets, grouped from each asset's creator key (`creator_handle`, else `creator_url`). An untouched key is an implicit artist; renaming (user-defined name), pinning, hiding, merging several keys, or linking assets creates an artist record on the PC, which is authoritative. Links from 작가 지정 and 출처에서 작가 채우기 are separate link records; they never rewrite an asset's creator fields and can be detached. Assets without an artist are 작가 미상.
_Avoid_: 제작자 필드 수정, 태그로 된 작가, 컬렉션 메타데이터의 작가

**상위 분류 (Root Category)**:
분류 트리의 맨 위에서 작품과 태그를 묶는 사용자 정의 항목이다. 이름은 앱의 기능이나 감상 방식을 결정하지 않는다.
_Avoid_: 고정 콘텐츠 종류, 미디어 타입

**태그 (Tag)**:
캐릭터, 버전, 장르, 분위기처럼 별도의 작품으로 관리하지 않는 특징을 나타내는 분류 항목이다.
_Avoid_: 평면 키워드, 파일 폴더

**컬렉션 (Collection)**:
게임·만화·영화·AV 작품을 표지와 타입별 상세 정보로 모아 감상하는 단위다. 표지, 타입, 타입별 메타데이터(작가·감독·연도·점수 등), 대표 이미지를 가지며 속한 자산은 미디어 금고의 기존 자산을 참조한다. 단순한 자산 목록이나 앨범의 다른 이름이 아니다.
_Avoid_: 작품 (별도 엔티티), 폴더, 앨범, 라이브러리

**망가 (Manga browser)**

A reading area separate from the 만화 type in Collections. The PC browser has 카탈로그, 소미, 로컬 and 북마크. Tablet 카탈로그 groups the online sources and bookmarks. Reading or bookmarking an item does not create a Collection Work.

**소미 (Somi)**

The 코네 board, its locally indexed posts and the associated reader. A Somi bookmark identifies a post. Its availability and saved page follow the [Somi contract](docs/agents/somi-state-contract.md). The combined 북마크 view keeps Somi and Catalog identities separate.

**온라인 카탈로그 (Online Catalog)**:
원격 망가를 검색하고 즉시 열람하거나 북마크하는 독립적인 탐색 영역이다. 컬렉션의 외부 연결이나 작품 추가 provider가 아니며, 온라인 카탈로그의 북마크·열람 상태는 컬렉션을 생성하거나 갱신하지 않는다.
_Avoid_: 컬렉션 provider, 컬렉션 가져오기, 로컬 작품 데이터베이스

**컬렉션 유형 (Collection Type)**:
Collection types are game, manga, movie and AV, each with type-specific details. AV browsing and supported edits use Collections authority on PC and tablet; local jacket import/cropping remains PC-only.
_Avoid_: 콘텐츠 종류, 미디어 타입

**레거시 종류 (Legacy Kind)**:
구버전 컬렉션의 `info.txt`에 기록된 원본 `Type` 값이다. 현재 네 가지 컬렉션 유형(게임·만화·영화·AV)과 별개의 가져오기 출처 정보이며, `gacha` 항목을 일반 게임과 구별하는 데 사용한다.
_Avoid_: 컬렉션 유형, 네 번째 컬렉션 유형, 게임 캐릭터 유형

**대표 자산 (Cover Asset)**:
컬렉션의 표지로 지정한 하나의 정상 자산이다. 지정하지 않으면 빈 표지 상태를 보여주며, 표지로 지정된 자산이 휴지통으로 가거나 영구 삭제되면 자동으로 비워진다.
_Avoid_: 썸네일, 커버 사진, 별도 파일

**쇼케이스 (Showcase)**:
사용자가 특히 좋아하는 컬렉션을 게임·만화·영화·AV 유형별로 직접 선별하고 순서를 정해 감상하는 별도 전시 보기다. 순위 기능이 아니며 일반 Works 필터와 분리한다.
_Avoid_: 자동 즐겨찾기 그리드, 전체 타입 혼합 보기, 순위표

**개인 별점 (Personal Rating)**:
사용자가 컬렉션에 직접 매기는 5점 만점의 평가다. 0.5점 단위를 사용하며 외부 서비스 점수와 구별한다. 일반 컬렉션에서는 특정 별점과 정확히 일치하는 작품을 다시 찾는 필터로 사용한다.
_Avoid_: 외부 점수, 즐겨찾기, 쇼케이스 순위

**외부 메타데이터 (External Metadata)**:
SteamDB, IGDB, Kakao, MangaDex, TMDB 같은 외부 서비스에서 가져와 외부 연결에 보존한 작품 정보의 원본 snapshot이다. 로컬 작품 정보에 명시적으로 적용할 수 있지만 새로고침만으로 사용자 값을 덮어쓰지 않는다.
_Avoid_: 내 메모, 수동 메타데이터

**컬렉션 권한 (Collections Authority)**:
Since 2026-10-06 the Cloud API is the source of truth for Collection works, their artwork, external bindings and trash. The PC and the tablet change them only by sending authority commands (with receipts and revision checks) and read them back from the server's published state; the PC keeps a local replica. An operation that has no command yet is fenced on the PC with a clear message instead of writing locally.
_Avoid_: PC가 원본, 로컬 전용 쓰기, 동기화 백업

**외부 연결 (External Binding)**:
컬렉션과 provider의 외부 레코드를 잇는 identity 및 동기화 연결이다. 한 컬렉션은 MangaDex 작품 정보와 Kakao 한국 정발 정보처럼 목적이 다른 여러 외부 연결을 동시에 가질 수 있다.
_Avoid_: 메타데이터 출처, 단일 외부 ID, 다운로드 경로

**신간 감시 (Release Watch)**:
사용자가 선택한 외부 연결을 주기적으로 확인하여 작품의 출간 변경을 발견하고, 확인할 때까지 남겨 두는 기능이다.
_Avoid_: 자동 새로고침, 백그라운드 동기화

**출간 변경 (Release Change)**:
새 권의 발견이나 기존 권의 출간일·출간 상태 변경처럼 사용자가 아직 확인하지 않은 작품 출간 정보의 차이다.
_Avoid_: 일반 메타데이터 변경, 외부 snapshot 갱신

**작품 아트워크 (Work Artwork)**:
provider 또는 로컬 source에서 얻어 컬렉션의 표지·배경·hero·권별 표지 등에 사용하는 표현 이미지다. 사용자가 명시적으로 가져오기 전에는 자산이 아니며 Asset Library에 나타나지 않는다.
_Avoid_: 자산, 대표 자산, 파생 미디어

**권 (Volume)**:
만화 컬렉션 안에서 정수 권 번호로 식별되는 한 권의 출간 단위다. 같은 권의 구판·개정판·소형판 같은 변형은 별도 권이 아니라 판본으로 구분한다.
_Avoid_: 표지 파일, 권 라벨

**판본 (Edition)**:
같은 권에 속하는 기본판 또는 대체 출간 형태다. 판본이 달라도 권 번호와 작품 정체성은 공유한다.
_Avoid_: 독립 권, 표지 서랍

**수집 (Ingestion)**:
외부 파일을 라이브러리가 소유하고 관리하는 자산으로 받아들이는 과정이다.
_Avoid_: 다운로드, 단순 이동

**앱 전용 원본 (App-controlled Source)**:
앱이 직접 다운로드했거나 전용 수집함에 놓여 있어 앱이 생명주기를 통제할 수 있는 수집 전 파일이다.
_Avoid_: 사용자 원본, 임의 파일

**완전 중복 (Exact Duplicate)**:
파일 내용이 이미 보관된 자산과 완전히 같은 수집 대상이다. 새로운 자산으로 만들지 않는다.
_Avoid_: 유사 이미지

**유사 이미지 (Similar Image)**:
해상도, 압축, 크롭 등이 다르지만 시각적으로 같은 이미지일 가능성이 있어 사용자의 비교가 필요한 수집 대상이다.
_Avoid_: 완전 중복

**미분류함 (Unsorted Inbox)**:
수집은 완료됐지만 아직 분류 항목이 지정되지 않은 자산이 머무는 목록이다.
_Avoid_: 다운로드 폴더, 임시 파일

**검토 대기 (Review Queue)**:
유사 이미지 가능성처럼 사용자의 결정이 끝나기 전까지 수집 완료로 확정할 수 없는 대상을 모아 둔 목록이다.
_Avoid_: 미분류함, 오류 목록

**휴지통 (Library Trash)**:
라이브러리에서 삭제됐지만 설정된 보존 기간이 지나거나 사용자가 직접 비우기 전까지 파일과 분류 정보를 복원할 수 있는 자산 보관 상태다. 라이브러리 밖에 만들어진 복사본에는 영향을 주지 않는다.
_Avoid_: 운영체제 휴지통, 즉시 삭제

**라이브러리 검사 (Library Check)**:
라이브러리의 관리 정보와 자산 파일이 서로 일치하고 파일이 손상되지 않았는지 백그라운드에서 확인하는 사용자 실행 작업이다. 문제를 발견해도 자산을 임의로 삭제하거나 교체하지 않는다.
_Avoid_: 자동 복구, 시작 시 전체 검사

**누락 자산 (Missing Asset)**:
관리 정보는 남아 있지만 라이브러리가 보관해야 할 파일을 찾을 수 없거나 파일 내용이 달라진 자산이다. 분류와 출처 등의 정보는 보존하며, 내용이 정확히 같은 파일을 지정하면 연결을 복구할 수 있다.
_Avoid_: 삭제된 자산, 휴지통 자산

**즐겨찾기 (Favorite)**:
사용자가 자산에 켜거나 끌 수 있는 개인 선호 표시다.
_Avoid_: 별점, 외부 사이트의 좋아요 수

**출처 (Source)**:
자산을 발견한 웹페이지나 게시물을 다시 열 수 있게 보존하는 원본 주소다.
_Avoid_: 라이브러리 파일 경로, 다운로드 폴더

**수집일 (Collected At)**:
자산이 라이브러리에 들어온 날짜와 시간이다.
_Avoid_: 파일 생성일, 출처 게시일

**망가 루트 (Manga Root)**:
망가 시리즈 폴더들을 담고 있는 사용자가 선택한 상위 폴더다. 라이브러리와 독립적이며, 앱은 이 폴더의 파일을 복사하지 않고 참조만 한다.
_Avoid_: 라이브러리, 저장 폴더

**망가 시리즈 (Manga Series)**:
망가 루트 안의 폴더 하나에 담긴, 페이지 이미지들의 묶음이다. 제목·작가·갤러리 ID 같은 정보를 가질 수 있다.
_Avoid_: 작품, 폴더, 만화책

**망가 페이지 (Manga Page)**:
망가 시리즈 폴더 안의 개별 이미지 파일이다. 파일명의 숫자 순서가 읽는 순서다.
_Avoid_: 컷, 이미지, 자산

**망가 표지 (Manga Cover)**:
망가 시리즈의 첫 페이지에서 만든 대표 이미지다. 목록 그리드에 표시되며, 파생 미디어처럼 원본에서 다시 만들 수 있다.
_Avoid_: 썸네일, 커버 사진

**절약 모드 (Saving Mode)**:
PC가 뒤에서 하는 무거운 작업(미리보기 생성, 캐릭터 검토 수 세기, 백그라운드 동기화 등)을 줄이는 상태다. 사용자가 켜거나, 설정한 시간(기본 30분) 동안 Lakomics 창을 쓰지 않으면 자동으로 켜진다. 자동으로 켜진 상태는 저장하지 않아 앱을 다시 켜면 일반 모드로 시작한다. 끈 뒤 약 3분은 "해제 중"으로 천천히 돌아온다.
_Avoid_: 가벼운 모드(이전 이름), 전송 모드

**일반 모드 (Normal Mode)**:
절약 모드가 꺼진 평소 상태다. 상단바에는 표시하지 않는다.
_Avoid_: 전체 속도, 꺼짐
