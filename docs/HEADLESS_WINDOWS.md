# HdobbyDesk 2160 기기 등록

휴대폰과 접속 대상 Windows PC 모두 2160으로 업데이트한 뒤 기존 ID로 연결하세요.
새 기기라면 90초 안에 양쪽 화면에 표시되는 네 묶음이 모두 일치할 때만 양쪽에서 승인하세요.
등록 후에는 저장된 지문을 확인합니다. 기존 로그인 비밀번호 및 접속 권한 설정은 유지됩니다.
저장된 호스트 지문이 다르면 등록을 중단합니다. 이전 인증 방식으로 전환하지 않습니다.
직접 IP 접속은 기존 TLS 인증서 등록도 필요합니다. NAS 중계 서버 변경은 필요 없습니다.

## Windows 포터블 가상 화면

가상 화면은 Windows 11 22H2 이상 x64에서 지원합니다. Windows 10에서는 실제 모니터로 사용하세요.

1. 모니터를 연결한 상태에서 포터블 EXE를 열거나 ZIP을 새 폴더에 풀고 hdobbydesk.exe를 실행합니다. 첫 실행 때 Windows Installer에서 ZeroVDD 게시자 Preston Peranich를 확인하고 승인하세요. 취소하면 다음 실행 때 다시 묻지 않습니다.
2. 2158의 Virtual Display Driver(MikeTheTech)를 사용했다면 다른 프로그램과 공유하는지 확인하고 장치 관리자에서 이전 장치를 사용 안 함으로 설정하세요. 화면 설정에서 분리만 하면 이전 제어 통신이 남을 수 있습니다. 2156~2157의 USB Mobile Monitor도 자동 제거하지 않습니다.
3. 재시도는 ZIP의 Setup-Virtual-Display.cmd 또는 포터블 EXE의 --install-virtual-display 옵션을 사용하세요. ZeroVDD Virtual Display Adapter와 zerovdd-svc가 정상인지 확인하세요.
4. 기본 설정에서 실제 모니터가 모두 사라지면 서비스가 약 4초 후 1920×1080 60Hz 화면을 생성합니다. 물리 모니터가 돌아오면 대기 화면을 정리합니다. 이 동작은 원격 로그인과 독립적입니다. HdobbyDesk 포터블 자체의 로그인 전 자동 실행은 보장하지 않습니다.
5. 선택 시험은 실제 화면을 연결하고 ZIP의 hdobbydesk.exe --test-virtual-display 를 실행하세요. 45초 제한으로 보조 화면을 추가하고 원래 화면으로 복구합니다. 성공 시 종료 코드는 0입니다.

[ZeroVDD 0.1.5](https://github.com/zerovdd/zerovdd/releases/tag/v0.1.5) 공식 서명 MSI와 라이선스를 포함합니다. 드라이버와 자동 시작 서비스는 PC에 남으며 Windows 설정의 설치된 앱에서 제거할 수 있습니다. 트레이와 PATH 변경은 제외합니다. 서비스는 원격 파이프 클라이언트를 거부하지만 이 PC의 일반 사용자도 로컬에서 화면을 제어할 수 있습니다. 수동 화면 제어는 동봉 버전의 CLI 해시와 일치할 때 동작합니다.
