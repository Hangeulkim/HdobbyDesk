# HdobbyDesk 배포 및 업데이트

## 릴리스 난독화와 오류 분석

데스크톱은 저장소의 `build.py`, iOS는 `flutter/build_ios.sh`로 빌드한다. Android는 앱의 release Gradle 작업에서 Dart 난독화와 R8을 사용한다. Windows를 직접 조립할 때는 `flutter assemble`에 `-dDartObfuscation=true -dSplitDebugInfo=build/private-symbols/windows`를 함께 전달한다. 일반 `flutter build windows`만 실행하면 이 설정이 빠진다.

배포 전 `python scripts/check_release_symbols.py <APK 또는 Windows 번들 폴더/ZIP>`을 실행한다. Windows 설치 EXE를 만들기 전의 번들을 검사한다. 검사는 기존 빌드에서 보였던 Dart 식별자 두 개와 개발 파일이 섞였는지 확인한다. 모든 함수나 문자열의 은닉을 보장하지 않는다.

빌드별로 Flutter의 `*.symbols`와 Android의 `flutter/build/app/outputs/mapping/release/mapping.txt`를 설치 파일의 SHA-256과 함께 비공개로 보관한다. 기본 출력은 `flutter/build/private-symbols` 또는 `flutter/build/app/private-symbols` 아래에 있다. 빌드 폴더 정리 전에 따로 복사해야 한다. 오류 분석에는 해당 빌드 및 CPU와 일치하는 심볼을 사용한다. 예를 들어 `flutter symbolize -i trace.txt -d app.android-arm64.symbols`로 Dart 스택을 복원한다. 기기 인증에 필요한 JNI 이름과 통신 규약 문자열은 남는다.

일반 설정에서 시작 시 업데이트 확인을 끄면 앱이 예약한 조회와 내려받기를 취소한다. 확인만 켜면 시작 시 GitHub 최신 정식 릴리스의 작은 서명 파일만 읽고 새 버전이 있을 때 알린다. GitHub에 요청 IP와 대상 채널이 보인다. 서버 주소, 로그인 값, 기기 ID는 보내지 않는다. 자동 업데이트는 별도 선택이며 기본값은 꺼짐이다. 모바일 화면 공유, 감지된 접속 또는 앱 내 다른 화면이 열려 있으면 설치를 미룰 수 있다.

자동 설치를 선택하면 검증한 패키지를 운영체제 설치기로 넘긴다. Android는 기존 앱과 동일한 패키지 및 서명 키가 필요하며 출처 허용과 설치 확인이 필요할 수 있다. macOS에서는 서명하고 공증한 PKG를 Installer로 연다. Windows는 설치 기능을 지원하는 자체 포함 EXE에 `--silent-install`을 전달한다. ZIP이나 그 안의 단독 EXE를 배포용 설치 프로그램으로 사용하지 않는다. 관리자 권한이 필요한 경우 OS 승인이 필요하다. 설치 성공은 설치기에서 확인한다.

## 릴리스 담당자

1. 각 플랫폼을 빌드할 때 Android versionCode와 데스크톱 `flutter/lib/hdobby/updates.dart`의 빌드 번호를 올린다. 테스트 패키지는 `HDOBBY_SEPARATE=true`를 사용한다. Flutter 플러그인 등록을 생성하고 ARM64 네이티브 코어와 동일 NDK의 libc++_shared.so를 함께 패키징한다.
2. 앱 서명, 패키지 ID, 실제 기기 실행을 확인한다. 승인된 Windows 서명 계정에서 Python 3.11 이상과 cryptography를 이용한다. `scripts/sign_update.py`는 해당 계정의 DPAPI로 보호된 별도 배포 서명 키를 사용한다. 키 파일은 Git이나 릴리스에 포함하지 않는다. 계정 침해 시 키 사용 위험이 있으므로 키 복구와 교체는 별도 관리한다.
3. `python scripts/sign_update.py android-pq BUILD FILE.apk OUT` 형식으로 플랫폼마다 서명한다. 채널은 android, android-pq, windows, macos, nas이다. nas는 파일 대신 검토한 rustdesk/rustdesk-server 이미지의 sha256 다이제스트를 받는다. 이 스크립트는 외부 게시를 하지 않는다.
4. 승인한 산출물과 각 채널의 .update 파일, NAS용 release.pem을 같은 GitHub 정식 릴리스에 게시한다. 미리보기 릴리스는 조회하지 않는다. 앱은 배포용 RSA-4096 공개키의 고정된 지문과 SHA-256 서명, 채널, 빌드 번호, 파일 해시를 검사한다. 이 배포 서명은 원격 연결용 양자내성 인증과 독립적이며 양자내성 서명이 아니다. 키 교체에는 별도 신뢰 경로를 통한 앱 및 NAS 스크립트 교체가 필요하다.
