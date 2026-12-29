# Android 앱 업데이트

2163부터 설정의 **지금 업데이트 확인**을 누르면 서명된 Android 릴리스를 찾습니다.
시작 시 확인과 자동 업데이트는 기존 설정을 따릅니다. 설치는 Android 시스템에서 확인합니다.
앱이 직접 받은 APK는 새 버전 첫 실행 때 앱 캐시에서 정리합니다. 설치를 취소하면
검증된 파일을 다음 시도에 재사용합니다. 브라우저 다운로드 폴더에는 접근하지 않습니다.

## ARM64 릴리스 준비

1. 저장소 밖의 개인 작업 폴더에 서명된 `HdobbyDesk-Android-arm64-N.apk`를 둡니다.
   `N`은 Android versionCode와 같은 정수입니다. `aapt dump badging`으로 패키지
   `com.hdobby.hdobbydesk`와 버전을 확인합니다.
2. `apksigner verify --verbose --print-certs`로 APK를 검증합니다. 서명자 한 명의
   인증서 SHA-256 다이제스트를 `HD_CERT`에 넣습니다. 키 저장소와 키 비밀번호는
   임시 환경 변수 `HD_STORE_PASS`와 `HD_KEY_PASS`로만 전달합니다.
3. JDK 17 이상에서 다음 명령을 실행하고 임시 환경 변수를 지웁니다.

```sh
java scripts/SignAndroidUpdate.java "<keystore>" "<alias>" "<apk>" N
```

4. 생성된 `android.update`의 절대 경로를 `HDOBBY_SIGNED_FIXTURE`에 지정하고
   `flutter`에서 `flutter test test/hdobby_update_test.dart test/hdobby_android_update_test.dart`를 실행합니다.
   서명 검증이 실패하면 배포하지 않습니다. 이 서명은 일반 Android 채널에만 유효합니다.
5. 스테이징 변경을 검토하고 `python3 scripts/check_private_config.py`를 통과한 다음
   `mobile-N` 태그의 GitHub 릴리스에 APK와 `android.update`를 함께 첨부합니다.
   공개된 사전 릴리스도 확인 대상입니다. 앱은 최근 릴리스 30개에서 두 파일이 모두
   올라온 최신 Android 빌드를 찾습니다. 파일과 서명 키는 Git에 커밋하지 않습니다.
