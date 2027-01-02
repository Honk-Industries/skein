       IDENTIFICATION DIVISION.
       PROGRAM-ID. SANDBOX.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 SB-MAX-READ PIC S9(9) COMP-5 VALUE 32.
       01 SB-MAX-WRITE PIC S9(9) COMP-5 VALUE 32.
       01 SB-MAX-OWN PIC S9(9) COMP-5 VALUE 8.
       01 SB-MAX-KEYS PIC S9(9) COMP-5 VALUE 16.
       01 SB-OPENED PIC S9(4) COMP-5 VALUE 0.
       01 SB-READ-COUNT PIC S9(9) COMP-5 VALUE 0.
       01 SB-READS.
          05 SB-R OCCURS 32.
             10 SB-R-PATH PIC X(4096).
             10 SB-R-LEN PIC S9(9) COMP-5.
       01 SB-WRITE-COUNT PIC S9(9) COMP-5 VALUE 0.
       01 SB-WRITES.
          05 SB-W OCCURS 32.
             10 SB-W-PATH PIC X(4096).
             10 SB-W-LEN PIC S9(9) COMP-5.
       01 SB-OWN-COUNT PIC S9(9) COMP-5 VALUE 0.
       01 SB-OWNS.
          05 SB-O OCCURS 8.
             10 SB-O-PATH PIC X(4096).
             10 SB-O-LEN PIC S9(9) COMP-5.
       01 SB-KEY-COUNT PIC S9(9) COMP-5 VALUE 0.
       01 SB-KEYS-T.
          05 SB-K OCCURS 16.
             10 SB-K-PATH PIC X(4096).
             10 SB-K-LEN PIC S9(9) COMP-5.
       01 SB-TIMEOUT-S PIC S9(18) COMP-5 VALUE 60.
       01 SB-MAX-OUTPUT PIC S9(9) COMP-5 VALUE 16384.
       01 SB-HOME-OWN PIC X(4096).
       01 SB-HOME-OWNLEN PIC S9(9) COMP-5.
       01 SB-HOME-ENV PIC X(4096).
       01 SB-HOME-ENVLEN PIC S9(9) COMP-5.
       01 SB-USER PIC X(256).
       01 SB-USERLEN PIC S9(9) COMP-5.
       01 SB-HOMES.
          05 SB-H OCCURS 2.
             10 SB-H-PATH PIC X(4096).
             10 SB-H-LEN PIC S9(9) COMP-5.
       01 SB-RAW-READS.
          05 SB-RR OCCURS 32.
             10 SB-RR-PATH PIC X(4096).
             10 SB-RR-LEN PIC S9(9) COMP-5.
       01 SB-RAW-WRITES.
          05 SB-RW OCCURS 32.
             10 SB-RW-PATH PIC X(4096).
             10 SB-RW-LEN PIC S9(9) COMP-5.
       01 SB-RAW-R-COUNT PIC S9(9) COMP-5.
       01 SB-RAW-W-COUNT PIC S9(9) COMP-5.
       01 SB-CFG PIC X(4194304).
       01 SB-CFGLEN PIC S9(9) COMP-5.
       01 SB-ROOT PIC S9(9) COMP-5.
       01 SB-NODE PIC S9(9) COMP-5.
       01 SB-CHILD PIC S9(9) COMP-5.
       01 SB-TYPE PIC S9(9) COMP-5.
       01 SB-OK PIC S9(9) COMP-5.
       01 SB-VAL PIC S9(18) COMP-5.
       01 SB-JERR PIC X(32).
       01 SB-JERRPOS PIC S9(9) COMP-5.
       01 SB-KEY PIC X(256).
       01 SB-KEYLEN PIC S9(9) COMP-5.
       01 SB-STR PIC X(4096).
       01 SB-STRLEN PIC S9(9) COMP-5.
       01 SB-ERRBUF PIC X(512).
       01 SB-ERR PIC X(512).
       01 SB-FAIL PIC S9(4) COMP-5.
       01 SB-I PIC S9(9) COMP-5.
       01 SB-KK PIC S9(9) COMP-5.
       01 SB-J PIC S9(9) COMP-5.
       01 SB-N PIC S9(9) COMP-5.
       01 SB-CNT PIC S9(9) COMP-5.
       01 SB-ITEM PIC S9(9) COMP-5.
       01 SB-TMP1 PIC X(4096).
       01 SB-TMP1LEN PIC S9(9) COMP-5.
       01 SB-TMP2 PIC X(4096).
       01 SB-TMP2LEN PIC S9(9) COMP-5.
       01 SB-PATH1 PIC X(4096).
       01 SB-PATH1LEN PIC S9(9) COMP-5.
       01 SB-PATH2 PIC X(4096).
       01 SB-PATH2LEN PIC S9(9) COMP-5.
       01 SB-PATH3 PIC X(4096).
       01 SB-PATH3LEN PIC S9(9) COMP-5.
       01 SB-REAL PIC X(4096).
       01 SB-REALLEN PIC S9(9) COMP-5.
       01 SB-ISDIR PIC S9(9) COMP-5.
       01 SB-EXISTS PIC S9(9) COMP-5.
       01 SB-WITHIN PIC S9(4) COMP-5.
       01 SB-HIDDEN-I PIC S9(9) COMP-5.
       01 SB-HID-PREV PIC X(1024).
       01 SB-HID-PREVLEN PIC S9(9) COMP-5.
       01 SB-HID-HAS-PREV PIC S9(4) COMP-5.
       01 SB-HID-PREV-KEY PIC S9(4) COMP-5.
       01 SB-HID-CUR-KEY PIC S9(4) COMP-5.
       01 SB-HID-K PIC S9(9) COMP-5.
       01 SB-HID-CARGO-RESTLEN PIC S9(9) COMP-5.
       01 SB-C1 PIC X(4096).
       01 SB-C1LEN PIC S9(9) COMP-5.
       01 SB-C2 PIC X(4096).
       01 SB-C2LEN PIC S9(9) COMP-5.
       01 SB-BAD PIC S9(4) COMP-5.
       01 SB-HOMEPATH PIC X(4096).
       01 SB-HOMEPATHLEN PIC S9(9) COMP-5.
       01 SB-REL1 PIC X(4096).
       01 SB-REL1LEN PIC S9(9) COMP-5.
       01 SB-REL2 PIC X(4096).
       01 SB-REL2LEN PIC S9(9) COMP-5.
       01 SB-CH PIC X.
       01 SB-ORD PIC S9(9) COMP-5.
       01 SB-PROFILE PIC X(65536).
       01 SB-PROFILELEN PIC S9(9) COMP-5.
       01 SB-PROFILEMAX PIC S9(9) COMP-5 VALUE 65536.
       01 SB-TXT PIC X(1024).
       01 SB-TXTLEN PIC S9(9) COMP-5.
       01 SB-WORD PIC X(256).
       01 SB-WORDLEN PIC S9(9) COMP-5.
       01 SB-UP PIC X.
       01 SB-FMT-D PIC Z(17)9.
       01 SB-FMT-X PIC X(18).
       01 SB-FMT-N PIC S9(9) COMP-5.
       01 SB-FMT-S PIC X(32).
       01 SB-FMT-SLEN PIC S9(9) COMP-5.
       01 SB-ARGV PIC X(131072).
       01 SB-ARGVLEN PIC S9(9) COMP-5.
       01 SB-ARGVMAX PIC S9(9) COMP-5 VALUE 131072.
       01 SB-ENV PIC X(8192).
       01 SB-ENVLEN PIC S9(9) COMP-5.
       01 SB-ENVMAX PIC S9(9) COMP-5 VALUE 8192.
       01 SB-CMD PIC X(1048576).
       01 SB-CMDLEN PIC S9(9) COMP-5.
       01 SB-A PIC X(4096).
       01 SB-ALEN PIC S9(9) COMP-5.
       01 SB-ARG-BUF PIC X(131072).
       01 SB-ARG-BUFLEN PIC S9(9) COMP-5.
       01 SB-ARG-BUFMAX PIC S9(9) COMP-5 VALUE 131072.
       01 SB-NL PIC X VALUE X"0A".
       01 SB-START-PTR PIC S9(9) COMP-5.
       01 SB-ARG-I PIC S9(9) COMP-5.
       01 SB-ARG-PTR PIC S9(9) COMP-5.
       01 SB-OUT-CLOSED PIC S9(4) COMP-5.
       01 SB-READ-EOF PIC S9(4) COMP-5.
       01 SB-LINE-START PIC S9(9) COMP-5.
       01 SB-LINE-END PIC S9(9) COMP-5.
       01 SB-FIRST-LINE PIC X(512).
       01 SB-FIRST-LINELEN PIC S9(9) COMP-5.
       01 SB-FOUND-LINE PIC S9(4) COMP-5.
       01 SB-FMT-SMALL PIC Z(9).
       01 SB-FMT-SMALL-X PIC X(10).
       01 SB-COMMAND-PATH PIC X(128).
       01 SB-COMMAND-PATHLEN PIC S9(9) COMP-5 VALUE 0.
       01 SB-BIND-LEN PIC S9(9) COMP-5.
       01 SB-BIND-CAP PIC S9(9) COMP-5 VALUE 8192.
       01 SB-TMP-PTR PIC S9(9) COMP-5.
       01 SB-TMP-LEN PIC S9(9) COMP-5.
       01 SB-PROTECTED-NAMES.
          05 FILLER PIC X(16) VALUE "head".
          05 FILLER PIC X(16) VALUE ".cargo".
          05 FILLER PIC X(16) VALUE ".husky".
          05 FILLER PIC X(16) VALUE ".githooks".
          05 FILLER PIC X(16) VALUE ".claude".
          05 FILLER PIC X(16) VALUE ".codex".
          05 FILLER PIC X(16) VALUE ".skein".
          05 FILLER PIC X(16) VALUE ".agents".
          05 FILLER PIC X(16) VALUE ".cursor".
          05 FILLER PIC X(16) VALUE ".gemini".
          05 FILLER PIC X(16) VALUE ".vscode".
          05 FILLER PIC X(16) VALUE ".idea".
          05 FILLER PIC X(16) VALUE ".zed".
          05 FILLER PIC X(16) VALUE ".devcontainer".
          05 FILLER PIC X(16) VALUE ".docker".
          05 FILLER PIC X(16) VALUE ".mcp.json".
       01 SB-PROTECTED-TABLE REDEFINES SB-PROTECTED-NAMES.
          05 SB-PN PIC X(16) OCCURS 16.
       01 SB-SECRET-FILES.
          05 FILLER PIC X(24) VALUE "env".
          05 FILLER PIC X(24) VALUE "envrc".
          05 FILLER PIC X(24) VALUE "netrc".
          05 FILLER PIC X(24) VALUE "npmrc".
          05 FILLER PIC X(24) VALUE "pypirc".
          05 FILLER PIC X(24) VALUE "pgpass".
          05 FILLER PIC X(24) VALUE "git-credentials".
          05 FILLER PIC X(24) VALUE "credentials.json".
       01 SB-SECRET-FILES-TABLE REDEFINES SB-SECRET-FILES.
          05 SB-SF PIC X(24) OCCURS 8.
       01 SB-SECRET-KEYS.
          05 FILLER PIC X(16) VALUE "rsa".
          05 FILLER PIC X(16) VALUE "dsa".
          05 FILLER PIC X(16) VALUE "ecdsa".
          05 FILLER PIC X(16) VALUE "ed25519".
       01 SB-SECRET-KEYS-TABLE REDEFINES SB-SECRET-KEYS.
          05 SB-SK PIC X(16) OCCURS 4.
       01 SB-SECRET-FOLDERS.
          05 FILLER PIC X(16) VALUE "ssh".
          05 FILLER PIC X(16) VALUE "aws".
          05 FILLER PIC X(16) VALUE "gnupg".
          05 FILLER PIC X(16) VALUE "hermes".
          05 FILLER PIC X(16) VALUE "kube".
       01 SB-SECRET-FOLDERS-TABLE REDEFINES SB-SECRET-FOLDERS.
          05 SB-SFD PIC X(16) OCCURS 5.
       01 SB-SECRET-EXTS.
          05 FILLER PIC X(16) VALUE "pem".
          05 FILLER PIC X(16) VALUE "key".
          05 FILLER PIC X(16) VALUE "p12".
          05 FILLER PIC X(16) VALUE "pfx".
       01 SB-SECRET-EXTS-TABLE REDEFINES SB-SECRET-EXTS.
          05 SB-SE PIC X(16) OCCURS 4.
       01 SB-COPY-MARKS.
          05 FILLER PIC X(16) VALUE "bak".
          05 FILLER PIC X(16) VALUE "backup".
          05 FILLER PIC X(16) VALUE "old".
          05 FILLER PIC X(16) VALUE "orig".
          05 FILLER PIC X(16) VALUE "original".
          05 FILLER PIC X(16) VALUE "copy".
          05 FILLER PIC X(16) VALUE "save".
          05 FILLER PIC X(16) VALUE "saved".
          05 FILLER PIC X(16) VALUE "prev".
          05 FILLER PIC X(16) VALUE "previous".
          05 FILLER PIC X(16) VALUE "tmp".
          05 FILLER PIC X(16) VALUE "temp".
          05 FILLER PIC X(16) VALUE "swp".
          05 FILLER PIC X(16) VALUE "swo".
          05 FILLER PIC X(16) VALUE "swn".
       01 SB-COPY-TABLE REDEFINES SB-COPY-MARKS.
          05 SB-CM PIC X(16) OCCURS 15.
       01 SB-BIND PIC X(8192).
       01 SB-BINDLEN PIC S9(9) COMP-5.
       01 SB-PROFILE-PATH PIC X(32) VALUE "/usr/bin/sandbox-exec".
       01 SB-PROFILE-PATHLEN PIC S9(9) COMP-5 VALUE 21.
       01 SB-CWD PIC X(4096).
       01 SB-CWDLEN PIC S9(9) COMP-5.
       01 SB-SENTINEL PIC X(4096).
       01 SB-SENTINELEN PIC S9(9) COMP-5.
       01 SB-SENTINEL-DIR PIC X(4096).
       01 SB-SENTINEL-DIRLEN PIC S9(9) COMP-5.
       01 SB-MARK PIC X(64).
       01 SB-OTHER PIC X(64).
       01 SB-TMPENV PIC X(4096).
       01 SB-TMPENVLEN PIC S9(9) COMP-5.
       01 SB-CPUS PIC S9(9) COMP-5.
       01 SB-LIMIT-SEC PIC S9(18) COMP-5.
       01 SB-START-SCRIPT PIC X(512).
       01 SB-START-LEN PIC S9(9) COMP-5.
       01 SB-LIMIT-MS PIC S9(18) COMP-5.
       01 SB-DEADLINE PIC S9(18) COMP-5.
       01 SB-NOW PIC S9(18) COMP-5.
       01 SB-REMAIN PIC S9(18) COMP-5.
       01 SB-POLLMS PIC S9(9) COMP-5.
       01 SB-EXISTS2 PIC S9(9) COMP-5.
       01 SB-PIPE-OUT.
          05 SB-PO-FD PIC S9(9) COMP-5 OCCURS 2.
       01 SB-PIPE-IN.
          05 SB-PI-FD PIC S9(9) COMP-5 OCCURS 2.
       01 SB-PIPE-WAKE.
          05 SB-PW-FD PIC S9(9) COMP-5 OCCURS 2.
       01 SB-OUT-RD PIC S9(9) COMP-5.
       01 SB-ERR-WR PIC S9(9) COMP-5.
       01 SB-OUT-WR PIC S9(9) COMP-5.
       01 SB-IN-RD PIC S9(9) COMP-5.
       01 SB-IN-WR PIC S9(9) COMP-5.
       01 SB-WAKE-RD PIC S9(9) COMP-5.
       01 SB-WAKE-WR PIC S9(9) COMP-5.
       01 SB-NEWPG PIC S9(9) COMP-5 VALUE 1.
       01 SB-PID PIC S9(9) COMP-5.
       01 SB-RC PIC S9(9) COMP-5.
       01 SB-SPAWN-RC PIC S9(9) COMP-5.
       01 SB-SPAWNED PIC S9(4) COMP-5 VALUE 0.
       01 SB-POLL-FDS.
          05 SB-PF OCCURS 4.
             10 SB-PF-FD PIC S9(9) COMP-5.
             10 SB-PF-EV PIC S9(9) COMP-5.
             10 SB-PF-REV PIC S9(9) COMP-5.
       01 SB-POLL-N PIC S9(9) COMP-5.
       01 SB-POLL-RC PIC S9(9) COMP-5.
       01 SB-POLL-I PIC S9(9) COMP-5.
       01 SB-READ-BUF PIC X(65536).
       01 SB-READ-LEN PIC S9(9) COMP-5.
       01 SB-READ-RC PIC S9(9) COMP-5.
       01 SB-DRAIN-BUF PIC X(256).
       01 SB-DRAIN-LEN PIC S9(9) COMP-5.
       01 SB-DRAIN-RC PIC S9(9) COMP-5.
       01 SB-READ-LOOP PIC S9(4) COMP-5.
       01 SB-EXITED PIC S9(4) COMP-5.
       01 SB-TIMEDOUT PIC S9(4) COMP-5.
       01 SB-CANCELLED PIC S9(4) COMP-5.
       01 SB-LEAD-LOST PIC S9(4) COMP-5.
       01 SB-CHILD-DONE PIC S9(4) COMP-5.
       01 SB-WAIT-PID PIC S9(9) COMP-5.
       01 SB-WAIT-OPT PIC S9(9) COMP-5.
       01 SB-WAIT-STATUS PIC S9(9) COMP-5.
       01 SB-WAIT-RC PIC S9(9) COMP-5.
       01 SB-USER-US PIC S9(18) COMP-5.
       01 SB-SYSTEM-US PIC S9(18) COMP-5.
       01 SB-MAXRSS PIC S9(18) COMP-5.
       01 SB-HAVE-USAGE PIC S9(4) COMP-5.
       01 SB-END-KIND PIC S9(4) COMP-5.
       01 SB-END-VAL PIC S9(9) COMP-5.
       01 SB-SIG PIC S9(9) COMP-5.
       01 SB-CODE PIC S9(9) COMP-5.
       01 SB-HEAD PIC X(262144).
       01 SB-HEADLEN PIC S9(9) COMP-5.
       01 SB-TAIL PIC X(262144).
       01 SB-TAILLEN PIC S9(9) COMP-5.
       01 SB-TOTAL PIC S9(18) COMP-5.
       01 SB-HEAD-CAP PIC S9(9) COMP-5.
       01 SB-TAIL-CAP PIC S9(9) COMP-5.
       01 SB-CHUNK-LEN PIC S9(9) COMP-5.
       01 SB-FIRST-LEN PIC S9(9) COMP-5.
       01 SB-REST-LEN PIC S9(9) COMP-5.
       01 SB-REST-OFF PIC S9(9) COMP-5.
       01 SB-OVERFLOW PIC S9(9) COMP-5.
       01 SB-KEEP-LEN PIC S9(9) COMP-5.
       01 SB-OUT PIC X(1048576).
       01 SB-OUTLEN PIC S9(9) COMP-5.
       01 SB-OUTMAX PIC S9(9) COMP-5.
       01 SB-OMITTED PIC S9(18) COMP-5.
       01 SB-MARKER PIC X(128).
       01 SB-MARKERLEN PIC S9(9) COMP-5.
       01 SB-LEFT PIC X(512).
       01 SB-LEFTLEN PIC S9(9) COMP-5.
       01 SB-KEPT PIC X(4096).
       01 SB-KEPTLEN PIC S9(9) COMP-5.
       01 SB-KEEP-FLAG PIC S9(4) COMP-5.
       01 SB-USED-PRESENT PIC S9(4) COMP-5.
       01 SB-RSS-PRESENT PIC S9(4) COMP-5.
       01 SB-DIRBUF PIC X(262144).
       01 SB-DIRBUFLEN PIC S9(9) COMP-5.
       01 SB-DIRBUFMAX PIC S9(9) COMP-5 VALUE 262144.
       01 SB-DIRCOUNT PIC S9(9) COMP-5.
       01 SB-DIROFF PIC S9(9) COMP-5.
       01 SB-ENTRY-TYPE PIC X.
       01 SB-NAME PIC X(1024).
       01 SB-NAMELEN PIC S9(9) COMP-5.
       01 SB-STACK.
          05 SB-S OCCURS 64.
             10 SB-S-PATH PIC X(4096).
             10 SB-S-LEN PIC S9(9) COMP-5.
       01 SB-STACK-TOP PIC S9(9) COMP-5.
       01 SB-PROTECTED PIC S9(4) COMP-5.
       01 SB-LIST-ERR PIC S9(4) COMP-5.
       01 SB-LOWER PIC X(1024).
       01 SB-LOWERLEN PIC S9(9) COMP-5.
       01 SB-TMPCH PIC X.
       01 SB-TMPORD PIC S9(9) COMP-5.
       01 SB-SUB PIC X(1024).
       01 SB-SUBLEN PIC S9(9) COMP-5.
       01 SB-HAS-PERIOD PIC S9(4) COMP-5.
       01 SB-BARE-START PIC S9(9) COMP-5.
       01 SB-PREFIX-LEN PIC S9(9) COMP-5.
       01 SB-FOLDER-START PIC S9(9) COMP-5.
       01 SB-DOT-POS PIC S9(9) COMP-5.
       01 SB-REST PIC X(1024).
       01 SB-RESTLEN PIC S9(9) COMP-5.
       01 SB-MATCH PIC S9(4) COMP-5.
       01 SB-CUT PIC S9(9) COMP-5.
       01 SB-ID-POS PIC S9(9) COMP-5.
       01 SB-PUBLIC PIC S9(4) COMP-5.
       01 SB-WORDS.
          05 SB-WD OCCURS 32.
             10 SB-WD-TEXT PIC X(64).
             10 SB-WD-LEN PIC S9(9) COMP-5.
       01 SB-WORD-COUNT PIC S9(9) COMP-5.
       01 SB-SECRET-WORDS.
          05 SB-SW OCCURS 16.
             10 SB-SW-TEXT PIC X(64).
             10 SB-SW-LEN PIC S9(9) COMP-5.
       01 SB-ALLOW-DIR PIC X(4096).
       01 SB-ALLOW-DIRLEN PIC S9(9) COMP-5.
       01 SB-USER-PATH PIC X(4096).
       01 SB-USER-PATHLEN PIC S9(9) COMP-5.
       01 SB-UP-START PIC S9(9) COMP-5.
       01 SB-UP-END PIC S9(9) COMP-5.
       01 SB-UP-SEG PIC X(4096).
       01 SB-UP-SEGLEN PIC S9(9) COMP-5.
       01 SB-UP-REAL PIC X(4096).
       01 SB-UP-REALLEN PIC S9(9) COMP-5.
       01 SB-UP-WITHIN PIC S9(4) COMP-5.
       01 SB-UP-PRESENT PIC S9(4) COMP-5.
       01 SB-CARGO-FOUND PIC S9(4) COMP-5.
       01 SB-CARGO-PATH PIC X(4096).
       01 SB-CARGO-PATHLEN PIC S9(9) COMP-5.
       01 SB-PARENT PIC X(4096).
       01 SB-PARENTLEN PIC S9(9) COMP-5.
       01 SB-ANC PIC S9(9) COMP-5.
       01 SB-SDK PIC X(64) VALUE
          "/Library/Developer/CommandLineTools/SDKs/MacOSX.sdk".
       01 SB-SDK-LEN PIC S9(9) COMP-5 VALUE 51.
       01 SB-DEVELOPER PIC X(64) VALUE
          "/Library/Developer/CommandLineTools".
       01 SB-DEVELOPER-LEN PIC S9(9) COMP-5 VALUE 35.
       01 SB-PFDS.
          05 SB-PFD PIC S9(9) COMP-5 OCCURS 4.
       01 SB-PEVS.
          05 SB-PEV PIC S9(9) COMP-5 OCCURS 4.
       01 SB-PREVS.
          05 SB-PREV PIC S9(9) COMP-5 OCCURS 4.
       01 SB-SHIFT-BUF PIC X(262144).
       01 SB-ERRMAX PIC S9(9) COMP-5 VALUE 512.
       01 SB-SIGKILL PIC S9(9) COMP-5 VALUE 9.
       01 SB-MARKER-PTR PIC S9(9) COMP-5.
       01 SB-AFTER PIC X(1024).
       01 SB-AFTERLEN PIC S9(9) COMP-5.
       01 SB-AFTER-PRESENT PIC S9(4) COMP-5.
       01 SB-SUB-START PIC S9(9) COMP-5.
       01 SB-SUB-END PIC S9(9) COMP-5.
       01 SB-SUB-PRESENT PIC S9(4) COMP-5.
       01 SB-NEED-BOUNDARY PIC S9(4) COMP-5.
       01 SB-PROTECT-FLAG PIC S9(4) COMP-5.
       01 SB-SECRET-FLAG PIC S9(4) COMP-5.
       01 SB-KEY-FLAG PIC S9(4) COMP-5.
       01 SB-WORD-TRIM PIC X(64).
       01 SB-WORD-TRIMLEN PIC S9(9) COMP-5.
       01 SB-DOT-IDX PIC S9(9) COMP-5.
       01 SB-TMP-CH PIC X.
       01 SB-TMP-ORD PIC S9(9) COMP-5.
       01 SB-PATH-LEN2 PIC S9(9) COMP-5.
       01 SB-FIRST-NONEMPTY PIC X(512).
       01 SB-FIRST-NONEMPTYLEN PIC S9(9) COMP-5.
       01 SB-TRIM-START PIC S9(9) COMP-5.
       01 SB-TRIM-END PIC S9(9) COMP-5.
       01 SB-ENV-KEY PIC X(64).
       01 SB-ENV-KEYLEN PIC S9(9) COMP-5.
       01 SB-EMPTY PIC X VALUE SPACE.
       01 SB-SPACE PIC X(256) VALUE SPACES.
       01 SB-BASE-LINES.
          05 FILLER PIC X(48) VALUE "(version 1)".
          05 FILLER PIC X(48) VALUE "(deny default)".
          05 FILLER PIC X(48) VALUE "(deny file-test-existence)".
          05 FILLER PIC X(48) VALUE "(import ""dyld-support.sb"")".
          05 FILLER PIC X(48) VALUE "(allow syscall*)".
          05 FILLER PIC X(48) VALUE
             "(deny syscall-unix (syscall-number".
          05 FILLER PIC X(48) VALUE
             "SYS_getfsstat SYS_getfsstat64))".
          05 FILLER PIC X(48) VALUE "(allow sysctl-read)".
          05 FILLER PIC X(48) VALUE
             "(deny sysctl-read (sysctl-name-prefix".
          05 FILLER PIC X(48) VALUE """kern.procargs""))".
          05 FILLER PIC X(48) VALUE
             "(deny process-info-pidinfo (target others))".
          05 FILLER PIC X(48) VALUE
             "(allow process-fork process-exec".
          05 FILLER PIC X(48) VALUE "file-map-executable)".
          05 FILLER PIC X(48) VALUE
             "(allow signal (target same-sandbox))".
          05 FILLER PIC X(48) VALUE
             "(allow file-read* file-test-existence".
          05 FILLER PIC X(48) VALUE "file-write-data".
          05 FILLER PIC X(48) VALUE
             "(literal ""/dev/null"") (literal ""/dev/zero"")".
          05 FILLER PIC X(48) VALUE "(subpath ""/dev/fd"")".
          05 FILLER PIC X(48) VALUE
             "(literal ""/dev/stdin"") (literal ""/dev/stdout"")".
          05 FILLER PIC X(48) VALUE
             "(literal ""/dev/stderr""))".
          05 FILLER PIC X(48) VALUE
             "(allow file-read* file-test-existence".
          05 FILLER PIC X(48) VALUE
             "(literal ""/"") (literal ""/dev/random"")".
          05 FILLER PIC X(48) VALUE
             "(literal ""/dev/urandom"") (subpath ""/bin"")".
          05 FILLER PIC X(48) VALUE
             "(subpath ""/sbin"") (subpath ""/usr"")".
          05 FILLER PIC X(48) VALUE
             "(subpath ""/System"") (subpath ""/Library/Apple"")".
          05 FILLER PIC X(48) VALUE
             "(subpath ""/Library/Developer"")".
          05 FILLER PIC X(48) VALUE
             "(subpath ""/Applications/Xcode.app"")".
          05 FILLER PIC X(48) VALUE
             "(subpath ""/opt/homebrew/bin"")".
          05 FILLER PIC X(48) VALUE
             "(subpath ""/opt/homebrew/sbin"")".
          05 FILLER PIC X(48) VALUE
             "(subpath ""/opt/homebrew/opt"")".
          05 FILLER PIC X(48) VALUE
             "(subpath ""/opt/homebrew/lib"")".
          05 FILLER PIC X(48) VALUE
             "(subpath ""/opt/homebrew/libexec"")".
          05 FILLER PIC X(48) VALUE
             "(subpath ""/opt/homebrew/share"")".
          05 FILLER PIC X(48) VALUE
             "(subpath ""/opt/homebrew/include"")".
          05 FILLER PIC X(48) VALUE
             "(subpath ""/opt/homebrew/Cellar"")".
          05 FILLER PIC X(48) VALUE
             "(subpath ""/etc"") (subpath ""/private/etc"")".
          05 FILLER PIC X(48) VALUE
             "(subpath ""/private/var/select"")".
          05 FILLER PIC X(48) VALUE
             "(subpath ""/private/var/db/timezone"")".
          05 FILLER PIC X(48) VALUE
             "(literal ""/private/var/db/xcode_select_link"")".
          05 FILLER PIC X(48) VALUE
             "(subpath ""/private/var/db/dyld""))".
          05 FILLER PIC X(48) VALUE
             "(deny file-read* file-test-existence".
          05 FILLER PIC X(48) VALUE
             "(subpath ""/System/Volumes/Data""))".
          05 FILLER PIC X(48) VALUE
             "(allow file-read-metadata file-test-existence".
          05 FILLER PIC X(48) VALUE
             "(literal ""/tmp"") (literal ""/var"")".
          05 FILLER PIC X(48) VALUE
             "(literal ""/dev"") (literal ""/opt"")".
          05 FILLER PIC X(48) VALUE
             "(literal ""/opt/homebrew"")".
          05 FILLER PIC X(48) VALUE
             "(literal ""/Applications"")".
          05 FILLER PIC X(48) VALUE
             "(literal ""/Library"")".
          05 FILLER PIC X(48) VALUE
             "(literal ""/private/var/db""))".
       01 SB-BASE-TABLE REDEFINES SB-BASE-LINES.
          05 SB-BL PIC X(48) OCCURS 49.
       LINKAGE SECTION.
       01 L-CFG PIC X(4194304).
       01 L-CFGLEN PIC S9(9) COMP-5.
       01 L-CRED PIC X(4096).
       01 L-CREDLEN PIC S9(9) COMP-5.
       01 L-ERR PIC X(512).
       01 L-CMD PIC X(1048576).
       01 L-CMDLEN PIC S9(9) COMP-5.
       01 L-LIMIT-MS PIC S9(18) COMP-5.
       01 L-ENDKIND PIC S9(4) COMP-5.
       01 L-ENDVAL PIC S9(9) COMP-5.
       01 L-OUT PIC X(1048576).
       01 L-OUTMAX PIC S9(9) COMP-5.
       01 L-OUTLEN PIC S9(9) COMP-5.
       01 L-OMITTED PIC S9(18) COMP-5.
       01 L-LEFT PIC X(512).
       01 L-KEPT PIC X(4096).
       01 L-KEPTLEN PIC S9(9) COMP-5.
       01 L-USED-PRESENT PIC S9(4) COMP-5.
       01 L-USER-US PIC S9(18) COMP-5.
       01 L-SYSTEM-US PIC S9(18) COMP-5.
       01 L-PEAK-RSS PIC S9(18) COMP-5.
       01 L-RSS-PRESENT PIC S9(4) COMP-5.
       01 L-HIDDEN-PATH PIC X(4096).
       01 L-HIDDEN-PATHLEN PIC S9(9) COMP-5.
       01 L-HIDDEN-FLAG PIC S9(4) COMP-5.
       PROCEDURE DIVISION.
       ENTRY "SANDBOX-PATH-HIDDEN" USING L-HIDDEN-PATH
             L-HIDDEN-PATHLEN L-HIDDEN-FLAG.
           MOVE 0 TO L-HIDDEN-FLAG SB-HID-HAS-PREV
           MOVE 0 TO SB-HID-PREVLEN SB-HID-PREV-KEY
           MOVE SPACES TO SB-HID-PREV
           MOVE 1 TO SB-HIDDEN-I
           PERFORM UNTIL SB-HIDDEN-I > L-HIDDEN-PATHLEN OR
              L-HIDDEN-FLAG = 1
              IF L-HIDDEN-PATH(SB-HIDDEN-I:1) = "/"
                 ADD 1 TO SB-HIDDEN-I
              ELSE
                 MOVE 0 TO SB-NAMELEN
                 MOVE SPACES TO SB-NAME
                 PERFORM UNTIL SB-HIDDEN-I > L-HIDDEN-PATHLEN OR
                    L-HIDDEN-PATH(SB-HIDDEN-I:1) = "/"
                    IF SB-NAMELEN < 1024
                       ADD 1 TO SB-NAMELEN
                       MOVE L-HIDDEN-PATH(SB-HIDDEN-I:1)
                         TO SB-NAME(SB-NAMELEN:1)
                    END-IF
                    ADD 1 TO SB-HIDDEN-I
                 END-PERFORM
                 MOVE SPACES TO SB-LOWER
                 MOVE SB-NAMELEN TO SB-LOWERLEN
                 IF SB-NAMELEN > 0
                    MOVE FUNCTION LOWER-CASE(SB-NAME(1:SB-NAMELEN))
                      TO SB-LOWER(1:SB-NAMELEN)
                 END-IF
                 PERFORM SB-IS-PROTECTED
                 IF SB-PROTECTED = 1
                    MOVE 1 TO L-HIDDEN-FLAG
                 END-IF
                 PERFORM SB-HIDDEN-IS-KEY
                 MOVE SB-SECRET-FLAG TO SB-HID-CUR-KEY
                 IF SB-HID-HAS-PREV = 1 AND
                    SB-HID-PREV-KEY = 1
                    MOVE 1 TO L-HIDDEN-FLAG
                 END-IF
                 IF SB-HID-HAS-PREV = 1 AND
                    SB-HID-PREVLEN = 6 AND
                    SB-HID-PREV(1:6) = ".cargo"
                    IF SB-LOWERLEN >= 17 AND
                       SB-LOWER(1:17) = "credentials.toml"
                       COMPUTE SB-HID-CARGO-RESTLEN =
                          SB-LOWERLEN - 17
                       MOVE 0 TO SB-RESTLEN
                       MOVE SPACES TO SB-REST
                       IF SB-HID-CARGO-RESTLEN > 0
                          MOVE SB-LOWER(18:SB-HID-CARGO-RESTLEN)
                            TO SB-REST(1:SB-HID-CARGO-RESTLEN)
                          MOVE SB-HID-CARGO-RESTLEN TO SB-RESTLEN
                       END-IF
                       PERFORM SB-IS-COPY
                       IF SB-MATCH = 1
                          MOVE 1 TO L-HIDDEN-FLAG
                       END-IF
                    ELSE
                       IF SB-LOWERLEN >= 11 AND
                          SB-LOWER(1:11) = "credentials"
                          COMPUTE SB-HID-CARGO-RESTLEN =
                             SB-LOWERLEN - 11
                          MOVE 0 TO SB-RESTLEN
                          MOVE SPACES TO SB-REST
                          IF SB-HID-CARGO-RESTLEN > 0
                             MOVE SB-LOWER(12:SB-HID-CARGO-RESTLEN)
                               TO SB-REST(1:SB-HID-CARGO-RESTLEN)
                             MOVE SB-HID-CARGO-RESTLEN TO SB-RESTLEN
                          END-IF
                          PERFORM SB-IS-COPY
                          IF SB-MATCH = 1
                             MOVE 1 TO L-HIDDEN-FLAG
                          END-IF
                       END-IF
                    END-IF
                 END-IF
                 MOVE SB-LOWER TO SB-HID-PREV
                 MOVE SB-LOWERLEN TO SB-HID-PREVLEN
                 MOVE SB-HID-CUR-KEY TO SB-HID-PREV-KEY
                 MOVE 1 TO SB-HID-HAS-PREV
              END-IF
           END-PERFORM
           GOBACK.

       SB-HIDDEN-IS-KEY.
           MOVE 0 TO SB-SECRET-FLAG
           MOVE 1 TO SB-HID-K
           PERFORM UNTIL SB-HID-K > SB-LOWERLEN
              IF SB-LOWER(SB-HID-K:1) = "." OR
                 SB-LOWER(SB-HID-K:1) = "#"
                 ADD 1 TO SB-HID-K
              ELSE
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF SB-HID-K + 3 > SB-LOWERLEN
              EXIT PARAGRAPH
           END-IF
           IF SB-LOWER(SB-HID-K:3) NOT = "id_"
              EXIT PARAGRAPH
           END-IF
           ADD 3 TO SB-HID-K
           IF SB-HID-K <= SB-LOWERLEN
              IF SB-LOWER(SB-HID-K:3) = "rsa" OR
                 SB-LOWER(SB-HID-K:3) = "dsa"
                 ADD 3 TO SB-HID-K
                 IF SB-HID-K > SB-LOWERLEN OR
                    SB-LOWER(SB-HID-K:1) NOT >= "a" OR
                    SB-LOWER(SB-HID-K:1) NOT <= "z"
                    MOVE 1 TO SB-SECRET-FLAG
                 END-IF
                 EXIT PARAGRAPH
              END-IF
              IF SB-HID-K + 6 <= SB-LOWERLEN AND
                 SB-LOWER(SB-HID-K:6) = "ecdsa"
                 ADD 6 TO SB-HID-K
                 IF SB-HID-K > SB-LOWERLEN OR
                    SB-LOWER(SB-HID-K:1) NOT >= "a" OR
                    SB-LOWER(SB-HID-K:1) NOT <= "z"
                    MOVE 1 TO SB-SECRET-FLAG
                 END-IF
                 EXIT PARAGRAPH
              END-IF
              IF SB-HID-K + 7 <= SB-LOWERLEN AND
                 SB-LOWER(SB-HID-K:7) = "ed25519"
                 ADD 7 TO SB-HID-K
                 IF SB-HID-K > SB-LOWERLEN OR
                    SB-LOWER(SB-HID-K:1) NOT >= "a" OR
                    SB-LOWER(SB-HID-K:1) NOT <= "z"
                    MOVE 1 TO SB-SECRET-FLAG
                 END-IF
                 EXIT PARAGRAPH
              END-IF
           END-IF
           EXIT.

       ENTRY "SANDBOX-OPEN" USING L-CFG L-CFGLEN L-CRED L-CREDLEN
             L-ERR.
           MOVE SPACES TO L-ERR SB-ERR
           MOVE 0 TO SB-FAIL SB-OPENED SB-READ-COUNT SB-WRITE-COUNT
           MOVE 0 TO SB-OWN-COUNT SB-KEY-COUNT SB-RAW-R-COUNT
           MOVE 0 TO SB-RAW-W-COUNT
           MOVE 60 TO SB-TIMEOUT-S
           MOVE 16384 TO SB-MAX-OUTPUT
           MOVE L-CFG(1:L-CFGLEN) TO SB-CFG(1:L-CFGLEN)
           MOVE L-CFGLEN TO SB-CFGLEN
           PERFORM SB-PARSE-CONFIG
           IF SB-FAIL = 1
              MOVE SB-ERR TO L-ERR
              GOBACK
           END-IF
           PERFORM SB-VALIDATE-VIEW
           IF SB-FAIL = 1
              MOVE SB-ERR TO L-ERR
              GOBACK
           END-IF
           MOVE 1 TO SB-OPENED
           GOBACK.

       ENTRY "SANDBOX-RUN" USING L-CMD L-CMDLEN L-LIMIT-MS
             L-ENDKIND L-ENDVAL L-OUT L-OUTMAX L-OUTLEN L-OMITTED
             L-ERR L-LEFT L-KEPT L-KEPTLEN L-USED-PRESENT
             L-USER-US L-SYSTEM-US L-PEAK-RSS L-RSS-PRESENT.
           MOVE 0 TO L-ENDKIND L-ENDVAL L-OUTLEN L-OMITTED
           MOVE 0 TO L-KEPTLEN L-USED-PRESENT L-USER-US
           MOVE 0 TO L-SYSTEM-US L-PEAK-RSS L-RSS-PRESENT
           MOVE SPACES TO L-ERR L-LEFT L-KEPT
           IF SB-OPENED NOT = 1
              MOVE "view is not open" TO L-ERR
              GOBACK
           END-IF
           MOVE L-LIMIT-MS TO SB-LIMIT-MS
           IF SB-LIMIT-MS <= 0
              MOVE 1 TO SB-LIMIT-MS
           END-IF
           MOVE L-CMD(1:L-CMDLEN) TO SB-CMD(1:L-CMDLEN)
           MOVE L-CMDLEN TO SB-CMDLEN
           MOVE 1 TO SB-KEEP-FLAG
           PERFORM SB-RUN-COMMAND
           IF SB-ERR NOT = SPACES
              MOVE SB-ERR TO L-ERR
           END-IF
           MOVE SB-END-KIND TO L-ENDKIND
           MOVE SB-END-VAL TO L-ENDVAL
           MOVE SB-OUTLEN TO L-OUTLEN
           IF SB-OUTLEN > L-OUTMAX
              MOVE L-OUTMAX TO L-OUTLEN
           END-IF
           IF SB-OUTLEN > 0
              MOVE SB-OUT(1:SB-OUTLEN) TO L-OUT(1:SB-OUTLEN)
           END-IF
           MOVE SB-OMITTED TO L-OMITTED
           MOVE SB-LEFT TO L-LEFT
           MOVE SB-KEPT TO L-KEPT
           MOVE SB-KEPTLEN TO L-KEPTLEN
           MOVE SB-USED-PRESENT TO L-USED-PRESENT
           MOVE SB-USER-US TO L-USER-US
           MOVE SB-SYSTEM-US TO L-SYSTEM-US
           MOVE SB-MAXRSS TO L-PEAK-RSS
           MOVE SB-RSS-PRESENT TO L-RSS-PRESENT
           GOBACK.

       SB-PARSE-CONFIG.
           MOVE SPACES TO SB-JERR SB-KEY SB-STR
           CALL "JSON-PARSE" USING SB-CFG SB-CFGLEN SB-ROOT
             SB-JERR SB-JERRPOS
           IF SB-ROOT = 0
              MOVE SPACES TO SB-ERR
              STRING
                "invalid view settings: invalid" DELIMITED BY SIZE
                " JSON" DELIMITED BY SIZE
                INTO SB-ERR
              END-STRING
              MOVE 1 TO SB-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING SB-ROOT SB-TYPE
           IF SB-TYPE NOT = 1
              MOVE SPACES TO SB-ERR
              STRING
                "invalid view settings: expecte" DELIMITED BY SIZE
                "d an object" DELIMITED BY SIZE
                INTO SB-ERR
              END-STRING
              MOVE 1 TO SB-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-OBJECT-COUNT" USING SB-ROOT SB-CNT
           PERFORM VARYING SB-I FROM 1 BY 1 UNTIL SB-I > SB-CNT
              CALL "JSON-OBJECT-AT" USING SB-ROOT SB-I SB-CHILD
              CALL "JSON-GET-KEY" USING SB-CHILD SB-STR 4096
                SB-STRLEN SB-ERRBUF
              MOVE SB-STR(1:SB-STRLEN) TO SB-KEY(1:SB-STRLEN)
              MOVE SB-STRLEN TO SB-KEYLEN
              EVALUATE TRUE
                 WHEN SB-KEYLEN = 4 AND SB-KEY(1:4) = "read"
                   CONTINUE
                 WHEN SB-KEYLEN = 5 AND SB-KEY(1:5) = "write"
                   CONTINUE
                 WHEN SB-KEYLEN = 15 AND
                      SB-KEY(1:15) = "timeout_seconds"
                   CONTINUE
                 WHEN SB-KEYLEN = 16 AND
                      SB-KEY(1:16) = "max_output_bytes"
                   CONTINUE
                 WHEN OTHER
                   MOVE SPACES TO SB-ERR
                   STRING "invalid view settings: unknown field "
                     FUNCTION TRIM(SB-KEY) DELIMITED BY SIZE
                     INTO SB-ERR
                   END-STRING
                   MOVE 1 TO SB-FAIL
                   EXIT PERFORM
              END-EVALUATE
           END-PERFORM
           IF SB-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE "read" TO SB-KEY MOVE 4 TO SB-KEYLEN
           PERFORM SB-LOOKUP-KEY
           IF SB-CHILD = 0
              MOVE SPACES TO SB-ERR
              STRING
                "invalid view settings: missing" DELIMITED BY SIZE
                " field read" DELIMITED BY SIZE
                INTO SB-ERR
              END-STRING
              MOVE 1 TO SB-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE SB-CHILD TO SB-NODE
           PERFORM SB-READ-ARRAY-READ
           IF SB-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE "write" TO SB-KEY MOVE 5 TO SB-KEYLEN
           PERFORM SB-LOOKUP-KEY
           IF SB-CHILD > 0
              MOVE SB-CHILD TO SB-NODE
              PERFORM SB-READ-ARRAY-WRITE
              IF SB-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
           END-IF
           MOVE "timeout_seconds" TO SB-KEY MOVE 15 TO SB-KEYLEN
           PERFORM SB-LOOKUP-KEY
           IF SB-CHILD > 0
              CALL "JSON-GET-INT" USING SB-CHILD SB-VAL SB-OK
              IF SB-OK NOT = 1
                 MOVE SPACES TO SB-ERR
                 STRING
                   "invalid view settings: timeout" DELIMITED BY SIZE
                   "_seconds must be a number" DELIMITED BY SIZE
                   INTO SB-ERR
                 END-STRING
                 MOVE 1 TO SB-FAIL
                 EXIT PARAGRAPH
              END-IF
              MOVE SB-VAL TO SB-TIMEOUT-S
           END-IF
           MOVE "max_output_bytes" TO SB-KEY MOVE 16 TO SB-KEYLEN
           PERFORM SB-LOOKUP-KEY
           IF SB-CHILD > 0
              CALL "JSON-GET-INT" USING SB-CHILD SB-VAL SB-OK
              IF SB-OK NOT = 1
                 MOVE SPACES TO SB-ERR
                 STRING
                   "invalid view settings: max_out" DELIMITED BY SIZE
                   "put_bytes must be a number" DELIMITED BY SIZE
                   INTO SB-ERR
                 END-STRING
                 MOVE 1 TO SB-FAIL
                 EXIT PARAGRAPH
              END-IF
              MOVE SB-VAL TO SB-MAX-OUTPUT
           END-IF
           EXIT.

       SB-READ-ARRAY-READ.
           CALL "JSON-TYPE" USING SB-NODE SB-TYPE
           IF SB-TYPE NOT = 2
              MOVE SPACES TO SB-ERR
              STRING
                "invalid view settings: read mu" DELIMITED BY SIZE
                "st be an array" DELIMITED BY SIZE
                INTO SB-ERR
              END-STRING
              MOVE 1 TO SB-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-ARRAY-COUNT" USING SB-NODE SB-CNT
           MOVE 0 TO SB-RAW-R-COUNT
           PERFORM VARYING SB-I FROM 1 BY 1 UNTIL SB-I > SB-CNT
              CALL "JSON-ARRAY-AT" USING SB-NODE SB-I SB-ITEM
              CALL "JSON-GET-STRING" USING SB-ITEM SB-STR 4096
                SB-STRLEN SB-ERRBUF
              IF SB-ERRBUF NOT = SPACES
                 MOVE SPACES TO SB-ERR
                 STRING
                   "invalid view settings: read mu" DELIMITED BY SIZE
                   "st contain strings" DELIMITED BY SIZE
                   INTO SB-ERR
                 END-STRING
                 MOVE 1 TO SB-FAIL
                 EXIT PERFORM
              END-IF
              IF SB-RAW-R-COUNT >= SB-MAX-READ
                 MOVE SPACES TO SB-ERR
                 STRING
                   "resource_limit: view.read exce" DELIMITED BY SIZE
                   "eds 32 directories" DELIMITED BY SIZE
                   INTO SB-ERR
                 END-STRING
                 MOVE 1 TO SB-FAIL
                 EXIT PERFORM
              END-IF
              ADD 1 TO SB-RAW-R-COUNT
              MOVE SB-STR(1:SB-STRLEN)
                TO SB-RR-PATH(SB-RAW-R-COUNT)(1:SB-STRLEN)
              MOVE SB-STRLEN TO SB-RR-LEN(SB-RAW-R-COUNT)
           END-PERFORM
           EXIT.

       SB-READ-ARRAY-WRITE.
           CALL "JSON-TYPE" USING SB-NODE SB-TYPE
           IF SB-TYPE NOT = 2
              MOVE SPACES TO SB-ERR
              STRING
                "invalid view settings: write m" DELIMITED BY SIZE
                "ust be an array" DELIMITED BY SIZE
                INTO SB-ERR
              END-STRING
              MOVE 1 TO SB-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-ARRAY-COUNT" USING SB-NODE SB-CNT
           MOVE 0 TO SB-RAW-W-COUNT
           PERFORM VARYING SB-I FROM 1 BY 1 UNTIL SB-I > SB-CNT
              CALL "JSON-ARRAY-AT" USING SB-NODE SB-I SB-ITEM
              CALL "JSON-GET-STRING" USING SB-ITEM SB-STR 4096
                SB-STRLEN SB-ERRBUF
              IF SB-ERRBUF NOT = SPACES
                 MOVE SPACES TO SB-ERR
                 STRING
                   "invalid view settings: write m" DELIMITED BY SIZE
                   "ust contain strings" DELIMITED BY SIZE
                   INTO SB-ERR
                 END-STRING
                 MOVE 1 TO SB-FAIL
                 EXIT PERFORM
              END-IF
              IF SB-RAW-W-COUNT >= SB-MAX-WRITE
                 MOVE SPACES TO SB-ERR
                 STRING
                   "resource_limit: view.write exc" DELIMITED BY SIZE
                   "eeds 32 directories" DELIMITED BY SIZE
                   INTO SB-ERR
                 END-STRING
                 MOVE 1 TO SB-FAIL
                 EXIT PERFORM
              END-IF
              ADD 1 TO SB-RAW-W-COUNT
              MOVE SB-STR(1:SB-STRLEN)
                TO SB-RW-PATH(SB-RAW-W-COUNT)(1:SB-STRLEN)
              MOVE SB-STRLEN TO SB-RW-LEN(SB-RAW-W-COUNT)
           END-PERFORM
           EXIT.

       SB-LOOKUP-KEY.
           CALL "JSON-FIND" USING SB-ROOT SB-KEY SB-KEYLEN SB-CHILD
           EXIT.

       SB-VALIDATE-VIEW.
           IF SB-RAW-R-COUNT = 0
              MOVE SPACES TO SB-ERR
              STRING
                "view.read must contain at leas" DELIMITED BY SIZE
                "t one absolute path" DELIMITED BY SIZE
                INTO SB-ERR
              END-STRING
              MOVE 1 TO SB-FAIL
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING SB-I FROM 1 BY 1
              UNTIL SB-I > SB-RAW-R-COUNT
              MOVE SB-RR-PATH(SB-I) TO SB-PATH1
              MOVE SB-RR-LEN(SB-I) TO SB-PATH1LEN
              IF SB-PATH1LEN < 1 OR SB-PATH1(1:1) NOT = "/"
                 MOVE SPACES TO SB-ERR
                 STRING
                   "view.read must contain at leas" DELIMITED BY SIZE
                   "t one absolute path" DELIMITED BY SIZE
                   INTO SB-ERR
                 END-STRING
                 MOVE 1 TO SB-FAIL
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF SB-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING SB-I FROM 1 BY 1
              UNTIL SB-I > SB-RAW-W-COUNT
              MOVE SB-RW-PATH(SB-I) TO SB-PATH1
              MOVE SB-RW-LEN(SB-I) TO SB-PATH1LEN
              MOVE 0 TO SB-WITHIN
              PERFORM VARYING SB-J FROM 1 BY 1
                 UNTIL SB-J > SB-RAW-R-COUNT
                 MOVE SB-RW-PATH(SB-I) TO SB-C1
                 MOVE SB-RW-LEN(SB-I) TO SB-C1LEN
                 MOVE SB-RR-PATH(SB-J) TO SB-C2
                 MOVE SB-RR-LEN(SB-J) TO SB-C2LEN
                 PERFORM SB-PATH-CONTAINS
                 IF SB-WITHIN = 1
                    MOVE 1 TO SB-J
                    EXIT PERFORM
                 END-IF
              END-PERFORM
              IF SB-WITHIN NOT = 1
                 MOVE SPACES TO SB-ERR
                 STRING "view.write contains """ FUNCTION TRIM(SB-PATH1)
                   """, which is not inside a directory listed in "
                   "view.read" DELIMITED BY SIZE INTO SB-ERR
                 END-STRING
                 MOVE 1 TO SB-FAIL
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF SB-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF SB-TIMEOUT-S < 1 OR SB-TIMEOUT-S > 600
              MOVE SB-TIMEOUT-S TO SB-FMT-D
              MOVE SB-FMT-D TO SB-FMT-X
              MOVE SPACES TO SB-ERR
              STRING "view.timeout_seconds out of bounds (1..=600): "
                FUNCTION TRIM(SB-FMT-X) DELIMITED BY SIZE INTO SB-ERR
              END-STRING
              MOVE 1 TO SB-FAIL
              EXIT PARAGRAPH
           END-IF
           IF SB-MAX-OUTPUT < 256 OR SB-MAX-OUTPUT > 262144
              MOVE SB-MAX-OUTPUT TO SB-FMT-D
              MOVE SB-FMT-D TO SB-FMT-X
              MOVE SPACES TO SB-ERR
              STRING "view.max_output_bytes out of bounds "
                "(256..=262144): " FUNCTION TRIM(SB-FMT-X)
                DELIMITED BY SIZE INTO SB-ERR
              END-STRING
              MOVE 1 TO SB-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "sp_file_exists" USING SB-PROFILE-PATH
             SB-PROFILE-PATHLEN SB-EXISTS RETURNING SB-RC
           IF SB-EXISTS NOT = 1
              MOVE SPACES TO SB-ERR
              STRING
                "commands require macOS, becaus" DELIMITED BY SIZE
                "e sandboxing is not implemente" DELIMITED BY SIZE
                "d on this system. Only roles w" DELIMITED BY SIZE
                "hose view is null can be used" DELIMITED BY SIZE
                INTO SB-ERR
              END-STRING
              MOVE 1 TO SB-FAIL
              EXIT PARAGRAPH
           END-IF
           PERFORM SB-LOAD-HOMES
           IF SB-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM SB-BUILD-OWN-PLACES
           IF SB-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM SB-OPEN-READS
           IF SB-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF L-CREDLEN > 0
              MOVE L-CRED(1:L-CREDLEN) TO SB-PATH1(1:L-CREDLEN)
              MOVE L-CREDLEN TO SB-PATH1LEN
              CALL "sp_realpath" USING SB-PATH1 SB-PATH1LEN
                SB-REAL 4096 SB-REALLEN
              IF RETURN-CODE NOT = 0
                 MOVE SPACES TO SB-ERR
                 STRING "credential_file """ FUNCTION TRIM(SB-PATH1)
                   """: cannot resolve path" DELIMITED BY SIZE
                   INTO SB-ERR
                 END-STRING
                 MOVE 1 TO SB-FAIL
                 EXIT PARAGRAPH
              END-IF
              IF SB-REALLEN > 4096
                 MOVE "string_too_long" TO SB-ERR
                 MOVE 1 TO SB-FAIL
                 EXIT PARAGRAPH
              END-IF
              PERFORM SB-CHECK-PLAIN-REAL
              IF SB-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
              MOVE 1 TO SB-KEY-COUNT
              MOVE SB-REAL(1:SB-REALLEN)
                TO SB-K-PATH(1)(1:SB-REALLEN)
              MOVE SB-REALLEN TO SB-K-LEN(1)
           END-IF
           PERFORM SB-OPEN-WRITES
           IF SB-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           EXIT.

       SB-LOAD-HOMES.
           CALL "sp_get_home" USING SB-HOME-OWN 4096 SB-HOME-OWNLEN
             SB-USER 256 SB-USERLEN RETURNING SB-RC
           IF SB-RC NOT = 0
              MOVE SPACES TO SB-ERR
              STRING
                "the user database has no home " DELIMITED BY SIZE
                "directory for this user" DELIMITED BY SIZE
                INTO SB-ERR
              END-STRING
              MOVE 1 TO SB-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO SB-HOME-ENV
           ACCEPT SB-HOME-ENV FROM ENVIRONMENT "HOME"
           MOVE 0 TO SB-HOME-ENVLEN
           PERFORM VARYING SB-I FROM 4096 BY -1 UNTIL SB-I < 1 OR
              SB-HOME-ENV(SB-I:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE SB-I TO SB-HOME-ENVLEN
           IF SB-HOME-ENVLEN = 0
              MOVE SB-HOME-OWN(1:SB-HOME-OWNLEN)
                TO SB-HOME-ENV(1:SB-HOME-OWNLEN)
              MOVE SB-HOME-OWNLEN TO SB-HOME-ENVLEN
           END-IF
           MOVE SB-HOME-OWN TO SB-PATH1
           MOVE SB-HOME-OWNLEN TO SB-PATH1LEN
           MOVE SPACES TO SB-TXT
           STRING
             "the home directory in the user" DELIMITED BY SIZE
             " database" DELIMITED BY SIZE
             INTO SB-TXT
           END-STRING
           MOVE 40 TO SB-TXTLEN
           PERFORM SB-REAL-HOME
           IF SB-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE SB-PATH1 TO SB-H-PATH(1)
           MOVE SB-PATH1LEN TO SB-H-LEN(1)
           MOVE SB-HOME-ENV TO SB-PATH1
           MOVE SB-HOME-ENVLEN TO SB-PATH1LEN
           MOVE "HOME" TO SB-TXT
           MOVE 4 TO SB-TXTLEN
           PERFORM SB-REAL-HOME
           IF SB-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE SB-PATH1 TO SB-H-PATH(2)
           MOVE SB-PATH1LEN TO SB-H-LEN(2)
           EXIT.

       SB-REAL-HOME.
           IF SB-PATH1LEN < 1 OR SB-PATH1(1:1) NOT = "/"
              MOVE SPACES TO SB-ERR
              STRING FUNCTION TRIM(SB-TXT)
                " is not a valid path" DELIMITED BY SIZE INTO SB-ERR
              END-STRING
              MOVE 1 TO SB-FAIL
              EXIT PARAGRAPH
           END-IF
           PERFORM SB-HAS-DOTDOT
           IF SB-BAD = 1
              MOVE SPACES TO SB-ERR
              STRING FUNCTION TRIM(SB-TXT)
                " is not a valid path" DELIMITED BY SIZE INTO SB-ERR
              END-STRING
              MOVE 1 TO SB-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "sp_file_exists" USING SB-PATH1 SB-PATH1LEN
             SB-EXISTS RETURNING SB-RC
           IF SB-EXISTS = 1
              CALL "sp_realpath" USING SB-PATH1 SB-PATH1LEN
                SB-REAL 4096 SB-REALLEN
              IF RETURN-CODE = 0
                 MOVE SB-REAL(1:SB-REALLEN) TO SB-PATH1(1:SB-REALLEN)
                 MOVE SB-REALLEN TO SB-PATH1LEN
              END-IF
           END-IF
           EXIT.

       SB-HAS-DOTDOT.
           MOVE 0 TO SB-BAD
           MOVE 1 TO SB-I
           PERFORM UNTIL SB-I > SB-PATH1LEN
              IF SB-PATH1(SB-I:1) = "/"
                 ADD 1 TO SB-I
              ELSE
                 MOVE SB-I TO SB-J
                 PERFORM UNTIL SB-J > SB-PATH1LEN OR
                    SB-PATH1(SB-J:1) = "/"
                    ADD 1 TO SB-J
                 END-PERFORM
                 IF SB-J - SB-I = 2 AND
                    SB-PATH1(SB-I:2) = ".."
                    MOVE 1 TO SB-BAD
                    EXIT PARAGRAPH
                 END-IF
                 MOVE SB-J TO SB-I
              END-IF
           END-PERFORM
           EXIT.

       SB-BUILD-OWN-PLACES.
           MOVE 0 TO SB-OWN-COUNT
           MOVE "/.config/skein" TO SB-REL1
           MOVE 14 TO SB-REL1LEN
           MOVE "/.local/state/skein" TO SB-REL2
           MOVE 19 TO SB-REL2LEN
           PERFORM VARYING SB-I FROM 1 BY 1 UNTIL SB-I > 2
              MOVE SB-H-PATH(SB-I) TO SB-PATH1
              MOVE SB-H-LEN(SB-I) TO SB-PATH1LEN
              MOVE SB-REL1 TO SB-PATH2
              MOVE SB-REL1LEN TO SB-PATH2LEN
              PERFORM SB-JOIN-PATHS
              PERFORM SB-ADD-OWN
              IF SB-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
              MOVE SB-H-PATH(SB-I) TO SB-PATH1
              MOVE SB-H-LEN(SB-I) TO SB-PATH1LEN
              MOVE SB-REL2 TO SB-PATH2
              MOVE SB-REL2LEN TO SB-PATH2LEN
              PERFORM SB-JOIN-PATHS
              PERFORM SB-ADD-OWN
              IF SB-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
           END-PERFORM
           EXIT.

       SB-ADD-OWN.
           CALL "sp_file_exists" USING SB-PATH3 SB-PATH3LEN
             SB-EXISTS RETURNING SB-RC
           IF SB-EXISTS = 1
              CALL "sp_realpath" USING SB-PATH3 SB-PATH3LEN
                SB-REAL 4096 SB-REALLEN
              IF RETURN-CODE = 0
                 MOVE SB-REAL(1:SB-REALLEN)
                   TO SB-PATH3(1:SB-REALLEN)
                 MOVE SB-REALLEN TO SB-PATH3LEN
              END-IF
           END-IF
           IF SB-OWN-COUNT >= SB-MAX-OWN
              MOVE SPACES TO SB-ERR
              STRING
                "resource_limit: too many Skein" DELIMITED BY SIZE
                " directories" DELIMITED BY SIZE
                INTO SB-ERR
              END-STRING
              MOVE 1 TO SB-FAIL
              EXIT PARAGRAPH
           END-IF
           ADD 1 TO SB-OWN-COUNT
           MOVE SB-PATH3(1:SB-PATH3LEN)
             TO SB-O-PATH(SB-OWN-COUNT)(1:SB-PATH3LEN)
           MOVE SB-PATH3LEN TO SB-O-LEN(SB-OWN-COUNT)
           EXIT.

       SB-JOIN-PATHS.
           MOVE SPACES TO SB-PATH3
           IF SB-PATH1LEN > 0 AND
              SB-PATH1(SB-PATH1LEN:1) = "/"
              COMPUTE SB-PATH3LEN = SB-PATH1LEN + SB-PATH2LEN
              MOVE SB-PATH1(1:SB-PATH1LEN)
                TO SB-PATH3(1:SB-PATH1LEN)
              IF SB-PATH2LEN > 0
                 MOVE SB-PATH2(1:SB-PATH2LEN)
                   TO SB-PATH3(SB-PATH1LEN + 1:SB-PATH2LEN)
              END-IF
           ELSE
              COMPUTE SB-PATH3LEN = SB-PATH1LEN + 1 + SB-PATH2LEN
              MOVE SB-PATH1(1:SB-PATH1LEN)
                TO SB-PATH3(1:SB-PATH1LEN)
              MOVE "/" TO SB-PATH3(SB-PATH1LEN + 1:1)
              IF SB-PATH2LEN > 0
                 MOVE SB-PATH2(1:SB-PATH2LEN)
                   TO SB-PATH3(SB-PATH1LEN + 2:SB-PATH2LEN)
              END-IF
           END-IF
           EXIT.

       SB-OPEN-READS.
           MOVE 0 TO SB-READ-COUNT
           PERFORM VARYING SB-I FROM 1 BY 1
              UNTIL SB-I > SB-RAW-R-COUNT
              MOVE SB-RR-PATH(SB-I) TO SB-PATH1
              MOVE SB-RR-LEN(SB-I) TO SB-PATH1LEN
              PERFORM SB-OPEN-ONE-READ
              IF SB-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
           END-PERFORM
           EXIT.

       SB-OPEN-ONE-READ.
           CALL "sp_realpath" USING SB-PATH1 SB-PATH1LEN
             SB-REAL 4096 SB-REALLEN
           IF RETURN-CODE NOT = 0
              MOVE SPACES TO SB-ERR
              STRING "view directory """ FUNCTION TRIM(SB-PATH1)
                """: cannot resolve path" DELIMITED BY SIZE INTO SB-ERR
              END-STRING
              MOVE 1 TO SB-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE SB-REAL(1:SB-REALLEN) TO SB-PATH2(1:SB-REALLEN)
           MOVE SB-REALLEN TO SB-PATH2LEN
           CALL "sp_is_dir" USING SB-PATH2 SB-PATH2LEN SB-ISDIR
           IF SB-ISDIR NOT = 1
              MOVE SPACES TO SB-ERR
              STRING "view directory """ FUNCTION TRIM(SB-PATH1)
                """ is not a directory" DELIMITED BY SIZE INTO SB-ERR
              END-STRING
              MOVE 1 TO SB-FAIL
              EXIT PARAGRAPH
           END-IF
           PERFORM SB-CHECK-EXCLUDED
           IF SB-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM SB-CHECK-PLAIN-PATH2
           IF SB-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF SB-READ-COUNT >= SB-MAX-READ
              MOVE SPACES TO SB-ERR
              STRING
                "resource_limit: view.read exce" DELIMITED BY SIZE
                "eds 32 directories" DELIMITED BY SIZE
                INTO SB-ERR
              END-STRING
              MOVE 1 TO SB-FAIL
              EXIT PARAGRAPH
           END-IF
           ADD 1 TO SB-READ-COUNT
           MOVE SB-PATH2(1:SB-PATH2LEN)
             TO SB-R-PATH(SB-READ-COUNT)(1:SB-PATH2LEN)
           MOVE SB-PATH2LEN TO SB-R-LEN(SB-READ-COUNT)
           EXIT.

       SB-CHECK-EXCLUDED.
           MOVE 0 TO SB-WITHIN
           PERFORM VARYING SB-J FROM 1 BY 1 UNTIL SB-J > 2
              MOVE SB-H-PATH(SB-J) TO SB-C1
              MOVE SB-H-LEN(SB-J) TO SB-C1LEN
              MOVE SB-PATH2 TO SB-C2
              MOVE SB-PATH2LEN TO SB-C2LEN
              PERFORM SB-PATH-CONTAINS
              IF SB-WITHIN = 1
                 MOVE SPACES TO SB-ERR
                 STRING "view directory """ FUNCTION TRIM(SB-PATH1)
                   """ would expose the entire home directory"
                   DELIMITED BY SIZE INTO SB-ERR
                 END-STRING
                 MOVE 1 TO SB-FAIL
                 EXIT PARAGRAPH
              END-IF
           END-PERFORM
           MOVE 0 TO SB-WITHIN
           PERFORM VARYING SB-J FROM 1 BY 1
              UNTIL SB-J > SB-OWN-COUNT
              MOVE SB-PATH2 TO SB-C1
              MOVE SB-PATH2LEN TO SB-C1LEN
              MOVE SB-O-PATH(SB-J) TO SB-C2
              MOVE SB-O-LEN(SB-J) TO SB-C2LEN
              PERFORM SB-PATH-CONTAINS
              IF SB-WITHIN = 1
                 MOVE SPACES TO SB-ERR
                 STRING "view directory """ FUNCTION TRIM(SB-PATH1)
                   """ contains Skein's keys and threads"
                   DELIMITED BY SIZE INTO SB-ERR
                 END-STRING
                 MOVE 1 TO SB-FAIL
                 EXIT PARAGRAPH
              END-IF
           END-PERFORM
           EXIT.

       SB-PATH-CONTAINS.
           MOVE 0 TO SB-WITHIN
           IF SB-C2LEN < 1 OR SB-C2(1:1) NOT = "/"
              EXIT PARAGRAPH
           END-IF
           IF SB-C1LEN < SB-C2LEN
              EXIT PARAGRAPH
           END-IF
           IF SB-C1(1:SB-C2LEN) NOT = SB-C2(1:SB-C2LEN)
              EXIT PARAGRAPH
           END-IF
           IF SB-C1LEN = SB-C2LEN
              MOVE 1 TO SB-WITHIN
              EXIT PARAGRAPH
           END-IF
           IF SB-C2LEN = 1
              MOVE 1 TO SB-WITHIN
              EXIT PARAGRAPH
           END-IF
           IF SB-C1(SB-C2LEN + 1:1) = "/"
              MOVE 1 TO SB-WITHIN
           END-IF
           EXIT.

       SB-CHECK-PLAIN-PATH2.
           MOVE 0 TO SB-BAD
           PERFORM VARYING SB-J FROM 1 BY 1 UNTIL SB-J > SB-PATH2LEN
              MOVE FUNCTION ORD(SB-PATH2(SB-J:1)) TO SB-ORD
              IF SB-ORD < 33 OR SB-ORD = 127
                 MOVE 1 TO SB-BAD
              END-IF
           END-PERFORM
           IF SB-BAD = 1
              MOVE "string_too_long" TO SB-ERR
              MOVE 1 TO SB-FAIL
           END-IF
           EXIT.

       SB-CHECK-PLAIN-REAL.
           MOVE 0 TO SB-BAD
           PERFORM VARYING SB-J FROM 1 BY 1 UNTIL SB-J > SB-REALLEN
              MOVE FUNCTION ORD(SB-REAL(SB-J:1)) TO SB-ORD
              IF SB-ORD < 33 OR SB-ORD = 127
                 MOVE 1 TO SB-BAD
              END-IF
           END-PERFORM
           IF SB-BAD = 1
              MOVE "string_too_long" TO SB-ERR
              MOVE 1 TO SB-FAIL
           END-IF
           EXIT.

       SB-OPEN-WRITES.
           MOVE 0 TO SB-WRITE-COUNT
           PERFORM VARYING SB-I FROM 1 BY 1
              UNTIL SB-I > SB-RAW-W-COUNT
              MOVE SB-RW-PATH(SB-I) TO SB-PATH1
              MOVE SB-RW-LEN(SB-I) TO SB-PATH1LEN
              PERFORM SB-OPEN-ONE-WRITE
              IF SB-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
           END-PERFORM
           EXIT.

       SB-OPEN-ONE-WRITE.
           CALL "sp_realpath" USING SB-PATH1 SB-PATH1LEN
             SB-REAL 4096 SB-REALLEN
           IF RETURN-CODE NOT = 0
              MOVE SPACES TO SB-ERR
              STRING "view directory """ FUNCTION TRIM(SB-PATH1)
                """: cannot resolve path" DELIMITED BY SIZE INTO SB-ERR
              END-STRING
              MOVE 1 TO SB-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE SB-REAL(1:SB-REALLEN) TO SB-PATH2(1:SB-REALLEN)
           MOVE SB-REALLEN TO SB-PATH2LEN
           CALL "sp_is_dir" USING SB-PATH2 SB-PATH2LEN SB-ISDIR
           IF SB-ISDIR NOT = 1
              MOVE SPACES TO SB-ERR
              STRING "view.write: """ FUNCTION TRIM(SB-PATH1)
                """ is not inside a directory listed in view.read"
                DELIMITED BY SIZE INTO SB-ERR
              END-STRING
              MOVE 1 TO SB-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO SB-WITHIN
           PERFORM VARYING SB-J FROM 1 BY 1
              UNTIL SB-J > SB-READ-COUNT
              MOVE SB-PATH2 TO SB-C1
              MOVE SB-PATH2LEN TO SB-C1LEN
              MOVE SB-R-PATH(SB-J) TO SB-C2
              MOVE SB-R-LEN(SB-J) TO SB-C2LEN
              PERFORM SB-PATH-CONTAINS
              IF SB-WITHIN = 1
                 MOVE 1 TO SB-J
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF SB-WITHIN NOT = 1
              MOVE SPACES TO SB-ERR
              STRING "view.write: """ FUNCTION TRIM(SB-PATH1)
                """ is not inside a directory listed in view.read"
                DELIMITED BY SIZE INTO SB-ERR
              END-STRING
              MOVE 1 TO SB-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO SB-WITHIN
           PERFORM VARYING SB-J FROM 1 BY 1
              UNTIL SB-J > SB-OWN-COUNT
              MOVE SB-O-PATH(SB-J) TO SB-C1
              MOVE SB-O-LEN(SB-J) TO SB-C1LEN
              MOVE SB-PATH2 TO SB-C2
              MOVE SB-PATH2LEN TO SB-C2LEN
              PERFORM SB-PATH-CONTAINS
              IF SB-WITHIN = 1
                 MOVE SPACES TO SB-ERR
                 STRING "view.write: """ FUNCTION TRIM(SB-PATH1)
                   """ contains " FUNCTION TRIM(SB-O-PATH(SB-J))
                   ", which commands must not access"
                   DELIMITED BY SIZE INTO SB-ERR
                 END-STRING
                 MOVE 1 TO SB-FAIL
                 EXIT PARAGRAPH
              END-IF
           END-PERFORM
           MOVE 0 TO SB-WITHIN
           PERFORM VARYING SB-J FROM 1 BY 1
              UNTIL SB-J > SB-KEY-COUNT
              MOVE SB-K-PATH(SB-J) TO SB-C1
              MOVE SB-K-LEN(SB-J) TO SB-C1LEN
              MOVE SB-PATH2 TO SB-C2
              MOVE SB-PATH2LEN TO SB-C2LEN
              PERFORM SB-PATH-CONTAINS
              IF SB-WITHIN = 1
                 MOVE SPACES TO SB-ERR
                 STRING "view.write: """ FUNCTION TRIM(SB-PATH1)
                   """ contains " FUNCTION TRIM(SB-K-PATH(SB-J))
                   ", which commands must not access"
                   DELIMITED BY SIZE INTO SB-ERR
                 END-STRING
                 MOVE 1 TO SB-FAIL
                 EXIT PARAGRAPH
              END-IF
           END-PERFORM
           PERFORM SB-CHECK-PLAIN-PATH2
           IF SB-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF SB-WRITE-COUNT >= SB-MAX-WRITE
              MOVE SPACES TO SB-ERR
              STRING
                "resource_limit: view.write exc" DELIMITED BY SIZE
                "eeds 32 directories" DELIMITED BY SIZE
                INTO SB-ERR
              END-STRING
              MOVE 1 TO SB-FAIL
              EXIT PARAGRAPH
           END-IF
           ADD 1 TO SB-WRITE-COUNT
           MOVE SB-PATH2(1:SB-PATH2LEN)
             TO SB-W-PATH(SB-WRITE-COUNT)(1:SB-PATH2LEN)
           MOVE SB-PATH2LEN TO SB-W-LEN(SB-WRITE-COUNT)
           EXIT.

       SB-RUN-COMMAND.
           MOVE SPACES TO SB-ERR SB-LEFT SB-KEPT SB-OUT SB-MARKER
           MOVE 0 TO SB-END-KIND SB-END-VAL SB-OUTLEN SB-OMITTED
           MOVE 0 TO SB-KEPTLEN SB-USED-PRESENT SB-USER-US
           MOVE 0 TO SB-SYSTEM-US SB-MAXRSS SB-RSS-PRESENT
           MOVE 0 TO SB-HEADLEN SB-TAILLEN SB-TOTAL SB-OUT-CLOSED
           MOVE 0 TO SB-TIMEDOUT SB-CANCELLED SB-LEAD-LOST
           MOVE 0 TO SB-SPAWNED
           MOVE 0 TO SB-CHILD-DONE
           MOVE 0 TO SB-HAVE-USAGE SB-WAIT-RC SB-WAIT-STATUS
           MOVE 0 TO SB-LEFTLEN SB-PROFILELEN SB-ARGVLEN
           MOVE 0 TO SB-ENVLEN
           MOVE 1 TO SB-KEEP-FLAG
           MOVE -1 TO SB-PID SB-OUT-RD SB-OUT-WR SB-IN-RD SB-IN-WR
           MOVE -1 TO SB-WAKE-RD SB-WAKE-WR
           CALL "sp_lead_lost" USING SB-LEAD-LOST
           IF SB-LEAD-LOST = 1
              MOVE 1 TO SB-CANCELLED
              MOVE 3 TO SB-END-KIND
              MOVE 0 TO SB-END-VAL
              EXIT PARAGRAPH
           END-IF
           CALL "sp_cancel_requested" USING SB-CANCELLED
           IF SB-CANCELLED = 1
              MOVE 3 TO SB-END-KIND
              MOVE 0 TO SB-END-VAL
              EXIT PARAGRAPH
           END-IF
           PERFORM SB-MAKE-TEMPS
           IF SB-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           CALL "sp_mark_new" USING SB-MARK SB-OTHER
           PERFORM SB-BUILD-START-SCRIPT
           PERFORM SB-BUILD-PROFILE
           IF SB-FAIL = 1
              PERFORM SB-CLEANUP-TEMPS
              EXIT PARAGRAPH
           END-IF
           PERFORM SB-BUILD-ARGV
           IF SB-FAIL = 1
              PERFORM SB-CLEANUP-TEMPS
              EXIT PARAGRAPH
           END-IF
           PERFORM SB-BUILD-ENV
           IF SB-FAIL = 1
              PERFORM SB-CLEANUP-TEMPS
              EXIT PARAGRAPH
           END-IF
           PERFORM SB-START-CHILD
           IF SB-FAIL = 1
              PERFORM SB-CLEANUP-TEMPS
              EXIT PARAGRAPH
           END-IF
           IF SB-CANCELLED = 1 AND SB-PID < 1
              PERFORM SB-CLEANUP-TEMPS
              EXIT PARAGRAPH
           END-IF
           PERFORM SB-WATCH-CHILD
           PERFORM SB-TEARDOWN-CHILD
           PERFORM SB-RENDER-OUTPUT
           PERFORM SB-DETERMINE-END
           PERFORM SB-CHECK-STARTED
           IF SB-WRITE-COUNT > 0 AND SB-ERR = SPACES
              PERFORM SB-CHECK-TMP-PROTECTED
              IF SB-PROTECTED = 1
                 MOVE 0 TO SB-KEEP-FLAG
                 MOVE SB-TMP1(1:SB-TMP1LEN) TO SB-KEPT(1:SB-TMP1LEN)
                 MOVE SB-TMP1LEN TO SB-KEPTLEN
              END-IF
           END-IF
           PERFORM SB-CLEANUP-TEMPS
           EXIT.

       SB-MAKE-TEMPS.
           MOVE SPACES TO SB-TMPENV
           ACCEPT SB-TMPENV FROM ENVIRONMENT "TMPDIR"
           MOVE 0 TO SB-TMPENVLEN
           PERFORM VARYING SB-I FROM 4096 BY -1 UNTIL SB-I < 1 OR
              SB-TMPENV(SB-I:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE SB-I TO SB-TMPENVLEN
           IF SB-TMPENVLEN = 0
              MOVE "/tmp" TO SB-TMPENV
              MOVE 4 TO SB-TMPENVLEN
           END-IF
           CALL "sp_realpath" USING SB-TMPENV SB-TMPENVLEN
             SB-REAL 4096 SB-REALLEN
           IF RETURN-CODE NOT = 0
              MOVE SPACES TO SB-ERR
              STRING
                "temporary directory: cannot re" DELIMITED BY SIZE
                "solve path" DELIMITED BY SIZE
                INTO SB-ERR
              END-STRING
              MOVE 1 TO SB-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "sp_make_temp_dir" USING SB-REAL SB-REALLEN
             SB-TMP1 4096 SB-TMP1LEN
           IF RETURN-CODE NOT = 0
              MOVE SPACES TO SB-ERR
              STRING
                "temporary directory: cannot cr" DELIMITED BY SIZE
                "eate private folder" DELIMITED BY SIZE
                INTO SB-ERR
              END-STRING
              MOVE 1 TO SB-FAIL
              EXIT PARAGRAPH
           END-IF
           CALL "sp_make_temp_dir" USING SB-REAL SB-REALLEN
             SB-TMP2 4096 SB-TMP2LEN
           IF RETURN-CODE NOT = 0
              CALL "sp_remove_tree" USING SB-TMP1 SB-TMP1LEN
              MOVE SPACES TO SB-ERR
              STRING
                "temporary directory: cannot cr" DELIMITED BY SIZE
                "eate sentinel folder" DELIMITED BY SIZE
                INTO SB-ERR
              END-STRING
              MOVE 1 TO SB-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE SB-TMP2(1:SB-TMP2LEN) TO SB-SENTINEL-DIR(1:SB-TMP2LEN)
           MOVE SB-TMP2LEN TO SB-SENTINEL-DIRLEN
           MOVE SPACES TO SB-SENTINEL
           MOVE SB-TMP2(1:SB-TMP2LEN) TO SB-SENTINEL(1:SB-TMP2LEN)
           MOVE "/.skein-sandbox-started"
             TO SB-SENTINEL(SB-TMP2LEN + 1:23)
           COMPUTE SB-SENTINELEN = SB-TMP2LEN + 23
           EXIT.

       SB-CLEANUP-TEMPS.
           IF SB-SENTINEL-DIRLEN > 0
              CALL "sp_remove_tree" USING SB-SENTINEL-DIR
                SB-SENTINEL-DIRLEN
           END-IF
           IF SB-TMP1LEN > 0 AND SB-KEEP-FLAG = 1
              CALL "sp_remove_tree" USING SB-TMP1 SB-TMP1LEN
           END-IF
           EXIT.

       SB-BUILD-START-SCRIPT.
           MOVE SPACES TO SB-START-SCRIPT
           MOVE 1 TO SB-START-PTR
           STRING
             ": > ""$1""; s='HUP INT QUIT ABRT "
               DELIMITED BY SIZE
             "PIPE ALRM TERM XCPU VTALRM PROF "
               DELIMITED BY SIZE
             "USR1 USR2'; trap '' $s; { read -r _; "
               DELIMITED BY SIZE
             "kill -9 0; } <&0 >&- 2>&- & trap - $s; "
               DELIMITED BY SIZE
             "ulimit -c 0 -f 131072 -t ""$2"" && exec "
               DELIMITED BY SIZE
             "/bin/zsh --emulate sh -o no_rcs -c "
               DELIMITED BY SIZE
             """trap : EXIT; $3"" </dev/null"
               DELIMITED BY SIZE
             INTO SB-START-SCRIPT WITH POINTER SB-START-PTR
           END-STRING
           COMPUTE SB-START-LEN = SB-START-PTR - 1
           EXIT.

       SB-BUILD-PROFILE.
           MOVE 0 TO SB-PROFILELEN
           MOVE SPACES TO SB-PROFILE
           MOVE 0 TO SB-FAIL
           PERFORM VARYING SB-I FROM 1 BY 1 UNTIL SB-I > 49
              MOVE SB-BL(SB-I) TO SB-TXT
              PERFORM SB-P-ADD-TRIM
              PERFORM SB-P-ADD-NL
              IF SB-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
           END-PERFORM
           MOVE SPACES TO SB-TXT
           STRING
             "(allow file-read-metadata file" DELIMITED BY SIZE
             "-test-existence" DELIMITED BY SIZE
             INTO SB-TXT
           END-STRING
           PERFORM SB-P-ADD-TRIM
           PERFORM VARYING SB-I FROM 1 BY 1
              UNTIL SB-I > SB-READ-COUNT
              COMPUTE SB-VAL = SB-I - 1
              PERFORM SB-FMT-NUMBER
              MOVE SPACES TO SB-TXT
              STRING " (path-ancestors (param ""FOLDER"
                FUNCTION TRIM(SB-FMT-S) DELIMITED BY SIZE
                """))" DELIMITED BY SIZE INTO SB-TXT
              END-STRING
              PERFORM SB-P-ADD-TRIM
           END-PERFORM
           MOVE SPACES TO SB-TXT
           STRING
             " (path-ancestors (param ""TMP" DELIMITED BY SIZE
             """))" DELIMITED BY SIZE
             INTO SB-TXT
           END-STRING
           PERFORM SB-P-ADD-TRIM
           MOVE SPACES TO SB-TXT
           STRING
             " (path-ancestors (param ""STAR" DELIMITED BY SIZE
             "TED"")))" DELIMITED BY SIZE
             INTO SB-TXT
           END-STRING
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-NL
           MOVE SPACES TO SB-TXT
           STRING
             "(allow file-read* file-test-ex" DELIMITED BY SIZE
             "istence" DELIMITED BY SIZE
             INTO SB-TXT
           END-STRING
           PERFORM SB-P-ADD-TRIM
           PERFORM VARYING SB-I FROM 1 BY 1
              UNTIL SB-I > SB-READ-COUNT
              COMPUTE SB-VAL = SB-I - 1
              PERFORM SB-FMT-NUMBER
              MOVE SPACES TO SB-TXT
              STRING " (subpath (param ""FOLDER"
                FUNCTION TRIM(SB-FMT-S) DELIMITED BY SIZE
                """))" DELIMITED BY SIZE INTO SB-TXT
              END-STRING
              PERFORM SB-P-ADD-TRIM
           END-PERFORM
           MOVE ")" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-NL
           PERFORM SB-P-GIT-CONFIG
           IF SB-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO SB-TXT
           STRING
             "(allow file-read* file-test-ex" DELIMITED BY SIZE
             "istence file-write* (subpath (" DELIMITED BY SIZE
             "param ""TMP"")))" DELIMITED BY SIZE
             INTO SB-TXT
           END-STRING
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-NL
           MOVE SPACES TO SB-TXT
           STRING
             "(allow file-read-metadata file" DELIMITED BY SIZE
             "-test-existence file-write* (l" DELIMITED BY SIZE
             "iteral (param ""STARTED"")))" DELIMITED BY SIZE
             INTO SB-TXT
           END-STRING
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-NL
           IF SB-WRITE-COUNT > 0
              PERFORM SB-P-CHANGES
              IF SB-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
           END-IF
           MOVE SPACES TO SB-TXT
           STRING
             "(allow mach-lookup (global-nam" DELIMITED BY SIZE
             "e (param ""MARK"")))" DELIMITED BY SIZE
             INTO SB-TXT
           END-STRING
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-NL
           MOVE SPACES TO SB-TXT
           STRING
             "(deny file-write-flags file-wr" DELIMITED BY SIZE
             "ite-setugid)" DELIMITED BY SIZE
             INTO SB-TXT
           END-STRING
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-NL
           MOVE SPACES TO SB-TXT
           STRING
             "(deny file-clone (vnode-type D" DELIMITED BY SIZE
             "IRECTORY))" DELIMITED BY SIZE
             INTO SB-TXT
           END-STRING
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-NL
           PERFORM SB-P-SECRETS
           IF SB-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO SB-TXT
           STRING
             "(deny file-read* file-test-exi" DELIMITED BY SIZE
             "stence file-write*" DELIMITED BY SIZE
             INTO SB-TXT
           END-STRING
           PERFORM SB-P-ADD-TRIM
           PERFORM VARYING SB-I FROM 1 BY 1
              UNTIL SB-I > SB-OWN-COUNT
              COMPUTE SB-VAL = SB-I - 1
              PERFORM SB-FMT-NUMBER
              MOVE SPACES TO SB-TXT
              STRING " (subpath (param ""OWN"
                FUNCTION TRIM(SB-FMT-S) DELIMITED BY SIZE
                """))" DELIMITED BY SIZE INTO SB-TXT
              END-STRING
              PERFORM SB-P-ADD-TRIM
           END-PERFORM
           PERFORM VARYING SB-I FROM 1 BY 1
              UNTIL SB-I > SB-KEY-COUNT
              COMPUTE SB-VAL = SB-I - 1
              PERFORM SB-FMT-NUMBER
              MOVE SPACES TO SB-TXT
              STRING " (prefix (param ""KEY"
                FUNCTION TRIM(SB-FMT-S) DELIMITED BY SIZE
                """))" DELIMITED BY SIZE INTO SB-TXT
              END-STRING
              PERFORM SB-P-ADD-TRIM
           END-PERFORM
           MOVE ")" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-NL
           MOVE SPACES TO SB-TXT
           STRING
             "(deny file-write-unlink (liter" DELIMITED BY SIZE
             "al (param ""STARTED"")) (regex" DELIMITED BY SIZE
             " #""/skein-[0-9a-f]+/\.skein-s" DELIMITED BY SIZE
             "andbox-started$""))" DELIMITED BY SIZE
             INTO SB-TXT
           END-STRING
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-NL
           EXIT.

       SB-P-ADD-TRIM.
           MOVE 0 TO SB-TXTLEN
           PERFORM VARYING SB-J FROM 1024 BY -1 UNTIL SB-J < 1 OR
              SB-TXT(SB-J:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE SB-J TO SB-TXTLEN
           IF SB-TXTLEN > 0
              IF SB-PROFILELEN + SB-TXTLEN > SB-PROFILEMAX
                 MOVE SPACES TO SB-ERR
                 STRING
                   "resource_limit: sandbox profil" DELIMITED BY SIZE
                   "e too large" DELIMITED BY SIZE
                   INTO SB-ERR
                 END-STRING
                 MOVE 1 TO SB-FAIL
                 EXIT PARAGRAPH
              END-IF
              MOVE SB-TXT(1:SB-TXTLEN)
                TO SB-PROFILE(SB-PROFILELEN + 1:SB-TXTLEN)
              ADD SB-TXTLEN TO SB-PROFILELEN
           END-IF
           EXIT.

       SB-P-ADD-NL.
           IF SB-PROFILELEN >= SB-PROFILEMAX
              MOVE SPACES TO SB-ERR
              STRING
                "resource_limit: sandbox profil" DELIMITED BY SIZE
                "e too large" DELIMITED BY SIZE
                INTO SB-ERR
              END-STRING
              MOVE 1 TO SB-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE X"0A" TO SB-PROFILE(SB-PROFILELEN + 1:1)
           ADD 1 TO SB-PROFILELEN
           EXIT.

       SB-P-ADD-EXACT.
           IF SB-TXTLEN > 0
              IF SB-PROFILELEN + SB-TXTLEN > SB-PROFILEMAX
                 MOVE SPACES TO SB-ERR
                 STRING
                   "resource_limit: sandbox profil" DELIMITED BY SIZE
                   "e too large" DELIMITED BY SIZE
                   INTO SB-ERR
                 END-STRING
                 MOVE 1 TO SB-FAIL
                 EXIT PARAGRAPH
              END-IF
              MOVE SB-TXT(1:SB-TXTLEN)
                TO SB-PROFILE(SB-PROFILELEN + 1:SB-TXTLEN)
              ADD SB-TXTLEN TO SB-PROFILELEN
           END-IF
           EXIT.

       SB-P-ANYCASE.
           MOVE 0 TO SB-TXTLEN
           PERFORM VARYING SB-J FROM 1 BY 1
              UNTIL SB-J > SB-WORDLEN
              MOVE SB-WORD(SB-J:1) TO SB-CH
              MOVE FUNCTION ORD(SB-CH) TO SB-ORD
              EVALUATE TRUE
                 WHEN SB-ORD >= 97 AND SB-ORD <= 122
                    MOVE "[" TO SB-TXT(SB-TXTLEN + 1:1)
                    MOVE SB-CH TO SB-TXT(SB-TXTLEN + 2:1)
                    MOVE FUNCTION UPPER-CASE(SB-CH)
                      TO SB-TXT(SB-TXTLEN + 3:1)
                    MOVE "]" TO SB-TXT(SB-TXTLEN + 4:1)
                    ADD 4 TO SB-TXTLEN
                 WHEN SB-ORD >= 65 AND SB-ORD <= 90
                    MOVE "[" TO SB-TXT(SB-TXTLEN + 1:1)
                    MOVE FUNCTION LOWER-CASE(SB-CH)
                      TO SB-TXT(SB-TXTLEN + 2:1)
                    MOVE SB-CH TO SB-TXT(SB-TXTLEN + 3:1)
                    MOVE "]" TO SB-TXT(SB-TXTLEN + 4:1)
                    ADD 4 TO SB-TXTLEN
                 WHEN SB-CH = "."
                    MOVE "\." TO SB-TXT(SB-TXTLEN + 1:2)
                    ADD 2 TO SB-TXTLEN
                 WHEN OTHER
                    MOVE SB-CH TO SB-TXT(SB-TXTLEN + 1:1)
                    ADD 1 TO SB-TXTLEN
              END-EVALUATE
           END-PERFORM
           EXIT.

       SB-P-ADD-WORD-RAW.
           MOVE 0 TO SB-WORDLEN
           PERFORM VARYING SB-J FROM 1024 BY -1 UNTIL SB-J < 1 OR
              SB-TXT(SB-J:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE SB-J TO SB-WORDLEN
           MOVE SB-TXT(1:SB-WORDLEN) TO SB-WORD(1:SB-WORDLEN)
           PERFORM SB-P-ANYCASE
           PERFORM SB-P-ADD-EXACT
           EXIT.

       SB-P-ADD-WORD-REGEX.
           MOVE 0 TO SB-WORDLEN
           PERFORM VARYING SB-J FROM 1024 BY -1 UNTIL SB-J < 1 OR
              SB-TXT(SB-J:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE SB-J TO SB-WORDLEN
           MOVE SB-TXT(1:SB-WORDLEN) TO SB-WORD(1:SB-WORDLEN)
           MOVE "(" TO SB-TXT
           MOVE 1 TO SB-TXTLEN
           PERFORM SB-P-ADD-EXACT
           PERFORM SB-P-ANYCASE
           PERFORM SB-P-ADD-EXACT
           MOVE ")" TO SB-TXT
           MOVE 1 TO SB-TXTLEN
           PERFORM SB-P-ADD-EXACT
           EXIT.

       SB-P-ADD-COPY.
           MOVE "(([-._ ]?[~#]|[-._ ](" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           PERFORM VARYING SB-I FROM 1 BY 1 UNTIL SB-I > 15
              IF SB-I > 1
                 MOVE "|" TO SB-TXT
                 PERFORM SB-P-ADD-TRIM
              END-IF
              MOVE SB-CM(SB-I) TO SB-TXT
              PERFORM SB-P-ADD-WORD-RAW
              IF SB-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
           END-PERFORM
           MOVE "|[0-9]))([^a-zA-Z/][^/]*)?)?" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           EXIT.

       SB-P-ADD-REFS.
           MOVE " (regex #""/\." TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           MOVE "git" TO SB-TXT
           PERFORM SB-P-ADD-WORD-REGEX
           MOVE "/(" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           MOVE "modules" TO SB-TXT
           PERFORM SB-P-ADD-WORD-REGEX
           MOVE "/.*/)?" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           MOVE "(" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           MOVE "refs" TO SB-TXT
           PERFORM SB-P-ADD-WORD-RAW
           MOVE "|" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           MOVE "logs" TO SB-TXT
           PERFORM SB-P-ADD-WORD-RAW
           MOVE ")" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           MOVE "/"")" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           EXIT.

       SB-P-GIT-CONFIG.
           MOVE SPACES TO SB-TXT
           STRING
             "(deny (with errno ENOENT) file" DELIMITED BY SIZE
             "-read* file-test-existence" DELIMITED BY SIZE
             INTO SB-TXT
           END-STRING
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-NL
           MOVE "  (require-all (regex #""/\." TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           MOVE "git" TO SB-TXT
           MOVE 3 TO SB-TXTLEN
           PERFORM SB-P-ADD-WORD-REGEX
           MOVE "/(" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           MOVE "modules" TO SB-TXT
           PERFORM SB-P-ADD-WORD-REGEX
           MOVE "/.*/)?" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           MOVE "config" TO SB-TXT
           PERFORM SB-P-ADD-WORD-REGEX
           MOVE "(\." TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           MOVE "(" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           MOVE "lock" TO SB-TXT
           PERFORM SB-P-ADD-WORD-RAW
           MOVE "|" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           MOVE "worktree" TO SB-TXT
           PERFORM SB-P-ADD-WORD-RAW
           MOVE ")" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           MOVE "|" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-COPY
           IF SB-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE ")$"") (require-not " TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-REFS
           MOVE ")))" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-NL
           EXIT.

       SB-P-CHANGES.
           MOVE "(allow file-write*" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           PERFORM VARYING SB-I FROM 1 BY 1
              UNTIL SB-I > SB-WRITE-COUNT
              COMPUTE SB-VAL = SB-I - 1
              PERFORM SB-FMT-NUMBER
              MOVE SPACES TO SB-TXT
              STRING " (subpath (param ""WRITE"
                FUNCTION TRIM(SB-FMT-S) DELIMITED BY SIZE
                """))" DELIMITED BY SIZE INTO SB-TXT
              END-STRING
              PERFORM SB-P-ADD-TRIM
           END-PERFORM
           MOVE ")" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-NL
           MOVE "(deny file-write-unlink" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           PERFORM VARYING SB-I FROM 1 BY 1
              UNTIL SB-I > SB-WRITE-COUNT
              COMPUTE SB-VAL = SB-I - 1
              PERFORM SB-FMT-NUMBER
              MOVE SPACES TO SB-TXT
              STRING " (literal (param ""WRITE"
                FUNCTION TRIM(SB-FMT-S) DELIMITED BY SIZE
                """))" DELIMITED BY SIZE INTO SB-TXT
              END-STRING
              PERFORM SB-P-ADD-TRIM
           END-PERFORM
           MOVE ")" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-NL
           MOVE "(deny file-write*" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-NL
           MOVE "  (regex #""\." TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           MOVE "git" TO SB-TXT
           MOVE 3 TO SB-TXTLEN
           PERFORM SB-P-ADD-WORD-REGEX
           MOVE "(/|$)"")" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-NL
           MOVE "  (regex #""/" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           MOVE "head" TO SB-TXT
           MOVE 4 TO SB-TXTLEN
           PERFORM SB-P-ADD-WORD-REGEX
           MOVE "$"")" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-NL
           MOVE "  (regex #""/\." TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           MOVE "cargo" TO SB-TXT
           MOVE 5 TO SB-TXTLEN
           PERFORM SB-P-ADD-WORD-REGEX
           MOVE "$"")" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-NL
           MOVE "  (regex #""/\.(" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           PERFORM VARYING SB-I FROM 1 BY 1 UNTIL SB-I > 14
              IF SB-I > 1
                 MOVE "|" TO SB-TXT
                 PERFORM SB-P-ADD-TRIM
              END-IF
              EVALUATE SB-I
                 WHEN 1 MOVE "husky" TO SB-TXT
                 WHEN 2 MOVE "githooks" TO SB-TXT
                 WHEN 3 MOVE "claude" TO SB-TXT
                 WHEN 4 MOVE "codex" TO SB-TXT
                 WHEN 5 MOVE "skein" TO SB-TXT
                 WHEN 6 MOVE "agents" TO SB-TXT
                 WHEN 7 MOVE "cursor" TO SB-TXT
                 WHEN 8 MOVE "gemini" TO SB-TXT
                 WHEN 9 MOVE "vscode" TO SB-TXT
                 WHEN 10 MOVE "idea" TO SB-TXT
                 WHEN 11 MOVE "zed" TO SB-TXT
                 WHEN 12 MOVE "devcontainer" TO SB-TXT
                 WHEN 13 MOVE "docker" TO SB-TXT
                 WHEN 14 MOVE "mcp.json" TO SB-TXT
              END-EVALUATE
              MOVE 0 TO SB-TXTLEN
              PERFORM VARYING SB-J FROM 64 BY -1 UNTIL SB-J < 1 OR
                 SB-TXT(SB-J:1) NOT = SPACE
                 CONTINUE
              END-PERFORM
              MOVE SB-J TO SB-TXTLEN
              PERFORM SB-P-ADD-WORD-REGEX
           END-PERFORM
           MOVE ")(/|$)""))" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-NL
           EXIT.

       SB-P-SECRETS.
           MOVE SPACES TO SB-TXT
           STRING
             "(deny file-read* file-test-exi" DELIMITED BY SIZE
             "stence file-write*" DELIMITED BY SIZE
             INTO SB-TXT
           END-STRING
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-NL
           MOVE SPACES TO SB-TXT
           STRING
             "  (subpath ""/Library/Keychain" DELIMITED BY SIZE
             "s"")" DELIMITED BY SIZE
             INTO SB-TXT
           END-STRING
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-NL
           MOVE "  (require-all (require-any" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-NL
           MOVE "    (regex #""/[.#]*\." TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-SECRET-FILES
           MOVE "([^a-zA-Z/][^/]*)?(/|$)"")" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-NL
           MOVE "    (regex #""/[.#]*" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           MOVE "id_" TO SB-TXT
           PERFORM SB-P-ADD-WORD-REGEX
           PERFORM SB-P-ADD-SECRET-KEYS
           MOVE "([^a-zA-Z/][^/]*)?/)"")" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-NL
           MOVE SPACES TO SB-TXT
           STRING
             "    (require-all (regex #""/[." DELIMITED BY SIZE
             "#]*" DELIMITED BY SIZE
             INTO SB-TXT
           END-STRING
           PERFORM SB-P-ADD-TRIM
           MOVE "id_" TO SB-TXT
           PERFORM SB-P-ADD-WORD-REGEX
           PERFORM SB-P-ADD-SECRET-KEYS
           MOVE "([^a-zA-Z/][^/]*)?$"")" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-NL
           MOVE SPACES TO SB-TXT
           STRING
             "      (require-any (vnode-type" DELIMITED BY SIZE
             " DIRECTORY) (require-not (rege" DELIMITED BY SIZE
             "x #""\." DELIMITED BY SIZE
             INTO SB-TXT
           END-STRING
           PERFORM SB-P-ADD-TRIM
           MOVE "pub" TO SB-TXT
           MOVE 3 TO SB-TXTLEN
           PERFORM SB-P-ADD-WORD-REGEX
           MOVE "$""))))" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-NL
           MOVE "    (regex #""/(\." TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-SECRET-FOLDERS
           MOVE "|" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           MOVE "keychains" TO SB-TXT
           MOVE 9 TO SB-TXTLEN
           PERFORM SB-P-ADD-WORD-REGEX
           MOVE ") " TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-COPY
           MOVE "(/|$)"")" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-NL
           MOVE "    (regex #""\." TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-SECRET-EXTS
           PERFORM SB-P-ADD-COPY
           MOVE "(/|$)"")" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-NL
           MOVE "    (regex #""/\." TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           MOVE "(" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-OTHERS
           MOVE ")" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-COPY
           MOVE "(/|$)"")" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           MOVE ") (require-not " TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-REFS
           MOVE ")))" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           PERFORM SB-P-ADD-NL
           EXIT.

       SB-P-ADD-SECRET-FILES.
           MOVE "(" TO SB-TXT
           MOVE 1 TO SB-TXTLEN
           PERFORM SB-P-ADD-EXACT
           PERFORM VARYING SB-I FROM 1 BY 1 UNTIL SB-I > 8
              IF SB-I > 1
                 MOVE "|" TO SB-TXT
                 PERFORM SB-P-ADD-TRIM
              END-IF
              MOVE SB-SF(SB-I) TO SB-TXT
              PERFORM SB-P-ADD-WORD-RAW
           END-PERFORM
           MOVE ")" TO SB-TXT
           MOVE 1 TO SB-TXTLEN
           PERFORM SB-P-ADD-EXACT
           EXIT.

       SB-P-ADD-SECRET-KEYS.
           MOVE "(" TO SB-TXT
           MOVE 1 TO SB-TXTLEN
           PERFORM SB-P-ADD-EXACT
           PERFORM VARYING SB-I FROM 1 BY 1 UNTIL SB-I > 4
              IF SB-I > 1
                 MOVE "|" TO SB-TXT
                 PERFORM SB-P-ADD-TRIM
              END-IF
              MOVE SB-SK(SB-I) TO SB-TXT
              PERFORM SB-P-ADD-WORD-RAW
           END-PERFORM
           MOVE ")" TO SB-TXT
           MOVE 1 TO SB-TXTLEN
           PERFORM SB-P-ADD-EXACT
           EXIT.

       SB-P-ADD-SECRET-FOLDERS.
           MOVE "(" TO SB-TXT
           MOVE 1 TO SB-TXTLEN
           PERFORM SB-P-ADD-EXACT
           PERFORM VARYING SB-I FROM 1 BY 1 UNTIL SB-I > 5
              IF SB-I > 1
                 MOVE "|" TO SB-TXT
                 PERFORM SB-P-ADD-TRIM
              END-IF
              MOVE SB-SFD(SB-I) TO SB-TXT
              PERFORM SB-P-ADD-WORD-RAW
           END-PERFORM
           MOVE ")" TO SB-TXT
           MOVE 1 TO SB-TXTLEN
           PERFORM SB-P-ADD-EXACT
           EXIT.

       SB-P-ADD-SECRET-EXTS.
           MOVE "(" TO SB-TXT
           MOVE 1 TO SB-TXTLEN
           PERFORM SB-P-ADD-EXACT
           PERFORM VARYING SB-I FROM 1 BY 1 UNTIL SB-I > 4
              IF SB-I > 1
                 MOVE "|" TO SB-TXT
                 PERFORM SB-P-ADD-TRIM
              END-IF
              MOVE SB-SE(SB-I) TO SB-TXT
              PERFORM SB-P-ADD-WORD-RAW
           END-PERFORM
           MOVE ")" TO SB-TXT
           MOVE 1 TO SB-TXTLEN
           PERFORM SB-P-ADD-EXACT
           EXIT.

       SB-P-ADD-OTHERS.
           MOVE "docker/config.json" TO SB-TXT
           PERFORM SB-P-ADD-WORD-RAW
           MOVE "|" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           MOVE "cargo/credentials" TO SB-TXT
           PERFORM SB-P-ADD-WORD-RAW
           MOVE "|" TO SB-TXT
           PERFORM SB-P-ADD-TRIM
           MOVE "cargo/credentials.toml" TO SB-TXT
           PERFORM SB-P-ADD-WORD-RAW
           EXIT.

       SB-FMT-NUMBER.
           MOVE SB-VAL TO SB-FMT-D
           MOVE SB-FMT-D TO SB-FMT-X
           MOVE SPACES TO SB-FMT-S
           MOVE 0 TO SB-FMT-SLEN
           PERFORM VARYING SB-J FROM 1 BY 1 UNTIL SB-J > 18
              IF SB-FMT-SLEN = 0
                 IF SB-FMT-X(SB-J:1) NOT = SPACE
                    ADD 1 TO SB-FMT-SLEN
                    MOVE SB-FMT-X(SB-J:1)
                      TO SB-FMT-S(SB-FMT-SLEN:1)
                 END-IF
              ELSE
                 ADD 1 TO SB-FMT-SLEN
                 MOVE SB-FMT-X(SB-J:1)
                   TO SB-FMT-S(SB-FMT-SLEN:1)
              END-IF
           END-PERFORM
           EXIT.

       SB-ARG-RESET.
           MOVE 0 TO SB-ARGVLEN
           MOVE SPACES TO SB-ARGV
           EXIT.

       SB-ARG-APPEND.
           IF SB-ARGVLEN + SB-ARG-BUFLEN + 1 > SB-ARGVMAX
              MOVE SPACES TO SB-ERR
              STRING
                "resource_limit: command argume" DELIMITED BY SIZE
                "nts too large" DELIMITED BY SIZE
                INTO SB-ERR
              END-STRING
              MOVE 1 TO SB-FAIL
              EXIT PARAGRAPH
           END-IF
           IF SB-ARG-BUFLEN > 0
              MOVE SB-ARG-BUF(1:SB-ARG-BUFLEN)
                TO SB-ARGV(SB-ARGVLEN + 1:SB-ARG-BUFLEN)
              ADD SB-ARG-BUFLEN TO SB-ARGVLEN
           END-IF
           MOVE X"00" TO SB-ARGV(SB-ARGVLEN + 1:1)
           ADD 1 TO SB-ARGVLEN
           EXIT.

       SB-ARG-ADD-BUF.
           PERFORM SB-ARG-APPEND
           EXIT.

       SB-ARG-ADD-LIT.
           MOVE SPACES TO SB-ARG-BUF
           MOVE 0 TO SB-ARG-BUFLEN
           PERFORM VARYING SB-J FROM 1024 BY -1 UNTIL SB-J < 1 OR
              SB-TXT(SB-J:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE SB-J TO SB-ARG-BUFLEN
           IF SB-ARG-BUFLEN > 0
              MOVE SB-TXT(1:SB-ARG-BUFLEN)
                TO SB-ARG-BUF(1:SB-ARG-BUFLEN)
           END-IF
           PERFORM SB-ARG-APPEND
           EXIT.

       SB-ARG-ADD-BIND.
           MOVE SPACES TO SB-ARG-BUF
           MOVE SB-BINDLEN TO SB-ARG-BUFLEN
           IF SB-BINDLEN > 0
              MOVE SB-BIND(1:SB-BINDLEN)
                TO SB-ARG-BUF(1:SB-BINDLEN)
           END-IF
           PERFORM SB-ARG-APPEND
           EXIT.

       SB-BUILD-BINDING.
           MOVE SPACES TO SB-BIND
           MOVE 1 TO SB-ARG-PTR
           STRING SB-ENV-KEY(1:SB-ENV-KEYLEN) DELIMITED BY SIZE
             "=" DELIMITED BY SIZE
             INTO SB-BIND WITH POINTER SB-ARG-PTR
           END-STRING
           COMPUTE SB-BINDLEN = SB-ARG-PTR - 1
           EXIT.

       SB-BUILD-BINDING-PATH.
           MOVE SPACES TO SB-BIND
           MOVE 1 TO SB-ARG-PTR
           STRING SB-ENV-KEY(1:SB-ENV-KEYLEN) DELIMITED BY SIZE
             "=" DELIMITED BY SIZE
             INTO SB-BIND WITH POINTER SB-ARG-PTR
           END-STRING
           COMPUTE SB-BINDLEN = SB-ARG-PTR - 1
           EXIT.

       SB-BUILD-ARGV.
           PERFORM SB-ARG-RESET
           MOVE 0 TO SB-FAIL
           MOVE SB-PROFILE-PATH TO SB-ARG-BUF
           MOVE SB-PROFILE-PATHLEN TO SB-ARG-BUFLEN
           PERFORM SB-ARG-APPEND
           MOVE "-p" TO SB-ARG-BUF
           MOVE 2 TO SB-ARG-BUFLEN
           PERFORM SB-ARG-APPEND
           MOVE SB-PROFILE TO SB-ARG-BUF
           MOVE SB-PROFILELEN TO SB-ARG-BUFLEN
           PERFORM SB-ARG-APPEND
           IF SB-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING SB-I FROM 1 BY 1
              UNTIL SB-I > SB-READ-COUNT
              MOVE "-D" TO SB-ARG-BUF
              MOVE 2 TO SB-ARG-BUFLEN
              PERFORM SB-ARG-APPEND
              COMPUTE SB-VAL = SB-I - 1
              PERFORM SB-FMT-NUMBER
              MOVE SPACES TO SB-ENV-KEY
              STRING "FOLDER" FUNCTION TRIM(SB-FMT-S)
                DELIMITED BY SIZE INTO SB-ENV-KEY
              END-STRING
              MOVE 0 TO SB-ENV-KEYLEN
              PERFORM VARYING SB-J FROM 64 BY -1 UNTIL SB-J < 1 OR
                 SB-ENV-KEY(SB-J:1) NOT = SPACE
                 CONTINUE
              END-PERFORM
              MOVE SB-J TO SB-ENV-KEYLEN
              PERFORM SB-BUILD-BINDING
              MOVE SB-R-PATH(SB-I)
                TO SB-BIND(SB-BINDLEN + 1:SB-R-LEN(SB-I))
              ADD SB-R-LEN(SB-I) TO SB-BINDLEN
              PERFORM SB-ARG-ADD-BIND
           END-PERFORM
           PERFORM VARYING SB-I FROM 1 BY 1
              UNTIL SB-I > SB-WRITE-COUNT
              MOVE "-D" TO SB-ARG-BUF
              MOVE 2 TO SB-ARG-BUFLEN
              PERFORM SB-ARG-APPEND
              COMPUTE SB-VAL = SB-I - 1
              PERFORM SB-FMT-NUMBER
              MOVE SPACES TO SB-ENV-KEY
              STRING "WRITE" FUNCTION TRIM(SB-FMT-S)
                DELIMITED BY SIZE INTO SB-ENV-KEY
              END-STRING
              MOVE 0 TO SB-ENV-KEYLEN
              PERFORM VARYING SB-J FROM 64 BY -1 UNTIL SB-J < 1 OR
                 SB-ENV-KEY(SB-J:1) NOT = SPACE
                 CONTINUE
              END-PERFORM
              MOVE SB-J TO SB-ENV-KEYLEN
              PERFORM SB-BUILD-BINDING
              MOVE SB-W-PATH(SB-I)
                TO SB-BIND(SB-BINDLEN + 1:SB-W-LEN(SB-I))
              ADD SB-W-LEN(SB-I) TO SB-BINDLEN
              PERFORM SB-ARG-ADD-BIND
           END-PERFORM
           PERFORM VARYING SB-I FROM 1 BY 1
              UNTIL SB-I > SB-OWN-COUNT
              MOVE "-D" TO SB-ARG-BUF
              MOVE 2 TO SB-ARG-BUFLEN
              PERFORM SB-ARG-APPEND
              COMPUTE SB-VAL = SB-I - 1
              PERFORM SB-FMT-NUMBER
              MOVE SPACES TO SB-ENV-KEY
              STRING "OWN" FUNCTION TRIM(SB-FMT-S)
                DELIMITED BY SIZE INTO SB-ENV-KEY
              END-STRING
              MOVE 0 TO SB-ENV-KEYLEN
              PERFORM VARYING SB-J FROM 64 BY -1 UNTIL SB-J < 1 OR
                 SB-ENV-KEY(SB-J:1) NOT = SPACE
                 CONTINUE
              END-PERFORM
              MOVE SB-J TO SB-ENV-KEYLEN
              PERFORM SB-BUILD-BINDING
              MOVE SB-O-PATH(SB-I)
                TO SB-BIND(SB-BINDLEN + 1:SB-O-LEN(SB-I))
              ADD SB-O-LEN(SB-I) TO SB-BINDLEN
              PERFORM SB-ARG-ADD-BIND
           END-PERFORM
           PERFORM VARYING SB-I FROM 1 BY 1
              UNTIL SB-I > SB-KEY-COUNT
              MOVE "-D" TO SB-ARG-BUF
              MOVE 2 TO SB-ARG-BUFLEN
              PERFORM SB-ARG-APPEND
              COMPUTE SB-VAL = SB-I - 1
              PERFORM SB-FMT-NUMBER
              MOVE SPACES TO SB-ENV-KEY
              STRING "KEY" FUNCTION TRIM(SB-FMT-S)
                DELIMITED BY SIZE INTO SB-ENV-KEY
              END-STRING
              MOVE 0 TO SB-ENV-KEYLEN
              PERFORM VARYING SB-J FROM 64 BY -1 UNTIL SB-J < 1 OR
                 SB-ENV-KEY(SB-J:1) NOT = SPACE
                 CONTINUE
              END-PERFORM
              MOVE SB-J TO SB-ENV-KEYLEN
              PERFORM SB-BUILD-BINDING
              MOVE SB-K-PATH(SB-I)
                TO SB-BIND(SB-BINDLEN + 1:SB-K-LEN(SB-I))
              ADD SB-K-LEN(SB-I) TO SB-BINDLEN
              PERFORM SB-ARG-ADD-BIND
           END-PERFORM
           MOVE "-D" TO SB-ARG-BUF
           MOVE 2 TO SB-ARG-BUFLEN
           PERFORM SB-ARG-APPEND
           MOVE "TMP" TO SB-ENV-KEY
           MOVE 3 TO SB-ENV-KEYLEN
           PERFORM SB-BUILD-BINDING
           MOVE SB-TMP1 TO SB-BIND(SB-BINDLEN + 1:SB-TMP1LEN)
           ADD SB-TMP1LEN TO SB-BINDLEN
           PERFORM SB-ARG-ADD-BIND
           MOVE "-D" TO SB-ARG-BUF
           MOVE 2 TO SB-ARG-BUFLEN
           PERFORM SB-ARG-APPEND
           MOVE "STARTED" TO SB-ENV-KEY
           MOVE 7 TO SB-ENV-KEYLEN
           PERFORM SB-BUILD-BINDING
           MOVE SB-SENTINEL TO SB-BIND(SB-BINDLEN + 1:SB-SENTINELEN)
           ADD SB-SENTINELEN TO SB-BINDLEN
           PERFORM SB-ARG-ADD-BIND
           MOVE "-D" TO SB-ARG-BUF
           MOVE 2 TO SB-ARG-BUFLEN
           PERFORM SB-ARG-APPEND
           MOVE "MARK" TO SB-ENV-KEY
           MOVE 4 TO SB-ENV-KEYLEN
           PERFORM SB-BUILD-BINDING
           MOVE 0 TO SB-J
           PERFORM VARYING SB-J FROM 64 BY -1 UNTIL SB-J < 1 OR
              SB-MARK(SB-J:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE SB-MARK(1:SB-J) TO SB-BIND(SB-BINDLEN + 1:SB-J)
           ADD SB-J TO SB-BINDLEN
           PERFORM SB-ARG-ADD-BIND
           MOVE "--" TO SB-ARG-BUF
           MOVE 2 TO SB-ARG-BUFLEN
           PERFORM SB-ARG-APPEND
           MOVE "/bin/sh" TO SB-ARG-BUF
           MOVE 7 TO SB-ARG-BUFLEN
           PERFORM SB-ARG-APPEND
           MOVE "-c" TO SB-ARG-BUF
           MOVE 2 TO SB-ARG-BUFLEN
           PERFORM SB-ARG-APPEND
           MOVE SPACES TO SB-ARG-BUF
           MOVE SB-START-LEN TO SB-ARG-BUFLEN
           MOVE SB-START-SCRIPT(1:SB-START-LEN)
             TO SB-ARG-BUF(1:SB-START-LEN)
           PERFORM SB-ARG-APPEND
           MOVE "sh" TO SB-ARG-BUF
           MOVE 2 TO SB-ARG-BUFLEN
           PERFORM SB-ARG-APPEND
           MOVE SPACES TO SB-ARG-BUF
           MOVE SB-SENTINELEN TO SB-ARG-BUFLEN
           MOVE SB-SENTINEL(1:SB-SENTINELEN)
             TO SB-ARG-BUF(1:SB-SENTINELEN)
           PERFORM SB-ARG-APPEND
           CALL "sp_cpu_count" USING SB-CPUS
           COMPUTE SB-LIMIT-SEC = SB-LIMIT-MS / 1000
           IF SB-LIMIT-SEC < 1
              MOVE 1 TO SB-LIMIT-SEC
           END-IF
           MULTIPLY SB-CPUS BY SB-LIMIT-SEC
           MOVE SB-LIMIT-SEC TO SB-VAL
           PERFORM SB-FMT-NUMBER
           MOVE SPACES TO SB-ARG-BUF
           MOVE SB-FMT-SLEN TO SB-ARG-BUFLEN
           MOVE SB-FMT-S(1:SB-FMT-SLEN)
             TO SB-ARG-BUF(1:SB-FMT-SLEN)
           PERFORM SB-ARG-APPEND
           IF SB-CMDLEN > SB-ARG-BUFMAX
              MOVE SPACES TO SB-ERR
              STRING
                "resource_limit: command too la" DELIMITED BY SIZE
                "rge" DELIMITED BY SIZE
                INTO SB-ERR
              END-STRING
              MOVE 1 TO SB-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO SB-ARG-BUF
           MOVE SB-CMDLEN TO SB-ARG-BUFLEN
           IF SB-CMDLEN > 0
              MOVE SB-CMD(1:SB-CMDLEN)
                TO SB-ARG-BUF(1:SB-CMDLEN)
           END-IF
           PERFORM SB-ARG-APPEND
           EXIT.

       SB-ENV-RESET.
           MOVE 0 TO SB-ENVLEN
           MOVE SPACES TO SB-ENV
           EXIT.

       SB-ENV-APPEND.
           IF SB-ENVLEN + SB-BINDLEN + 1 > SB-ENVMAX
              MOVE SPACES TO SB-ERR
              STRING
                "resource_limit: environment to" DELIMITED BY SIZE
                "o large" DELIMITED BY SIZE
                INTO SB-ERR
              END-STRING
              MOVE 1 TO SB-FAIL
              EXIT PARAGRAPH
           END-IF
           IF SB-BINDLEN > 0
              MOVE SB-BIND(1:SB-BINDLEN)
                TO SB-ENV(SB-ENVLEN + 1:SB-BINDLEN)
              ADD SB-BINDLEN TO SB-ENVLEN
           END-IF
           MOVE X"00" TO SB-ENV(SB-ENVLEN + 1:1)
           ADD 1 TO SB-ENVLEN
           EXIT.

       SB-ENV-ADD-PAIR.
           MOVE SPACES TO SB-BIND
           MOVE 1 TO SB-ARG-PTR
           STRING SB-ENV-KEY(1:SB-ENV-KEYLEN) DELIMITED BY SIZE
             "=" DELIMITED BY SIZE
             INTO SB-BIND WITH POINTER SB-ARG-PTR
           END-STRING
           COMPUTE SB-BINDLEN = SB-ARG-PTR - 1
           MOVE SB-TXT TO SB-BIND(SB-BINDLEN + 1:SB-TXTLEN)
           ADD SB-TXTLEN TO SB-BINDLEN
           PERFORM SB-ENV-APPEND
           EXIT.

       SB-ENV-ADD-PAIR-PATH.
           MOVE SPACES TO SB-BIND
           MOVE 1 TO SB-ARG-PTR
           STRING SB-ENV-KEY(1:SB-ENV-KEYLEN) DELIMITED BY SIZE
             "=" DELIMITED BY SIZE
             INTO SB-BIND WITH POINTER SB-ARG-PTR
           END-STRING
           COMPUTE SB-BINDLEN = SB-ARG-PTR - 1
           MOVE SB-TXT TO SB-BIND(SB-BINDLEN + 1:SB-TXTLEN)
           ADD SB-TXTLEN TO SB-BINDLEN
           PERFORM SB-ENV-APPEND
           EXIT.

       SB-ENV-SET-KEY.
           MOVE SPACES TO SB-ENV-KEY
           MOVE 1 TO SB-ARG-PTR
           STRING SB-TXT(1:SB-TXTLEN) DELIMITED BY SIZE
             INTO SB-ENV-KEY WITH POINTER SB-ARG-PTR
           END-STRING
           COMPUTE SB-ENV-KEYLEN = SB-ARG-PTR - 1
           EXIT.

       SB-BUILD-ENV.
           PERFORM SB-ENV-RESET
           MOVE 0 TO SB-FAIL
           PERFORM SB-SET-COMMAND-PATH
           PERFORM SB-BUILD-PATH
           MOVE "PATH" TO SB-ENV-KEY
           MOVE 4 TO SB-ENV-KEYLEN
           MOVE SPACES TO SB-BIND
           MOVE 1 TO SB-ARG-PTR
           STRING "PATH=" DELIMITED BY SIZE
             INTO SB-BIND WITH POINTER SB-ARG-PTR
           END-STRING
           COMPUTE SB-BINDLEN = SB-ARG-PTR - 1
           IF SB-ALLOW-DIRLEN > 0
              MOVE SB-ALLOW-DIR(1:SB-ALLOW-DIRLEN)
                TO SB-BIND(SB-BINDLEN + 1:SB-ALLOW-DIRLEN)
              ADD SB-ALLOW-DIRLEN TO SB-BINDLEN
           END-IF
           MOVE SB-COMMAND-PATH(1:SB-COMMAND-PATHLEN)
             TO SB-BIND(SB-BINDLEN + 1:SB-COMMAND-PATHLEN)
           ADD SB-COMMAND-PATHLEN TO SB-BINDLEN
           PERFORM SB-ENV-APPEND
           IF SB-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE "HOME" TO SB-ENV-KEY
           MOVE 4 TO SB-ENV-KEYLEN
           MOVE SB-TMP1 TO SB-TXT
           MOVE SB-TMP1LEN TO SB-TXTLEN
           PERFORM SB-ENV-ADD-PAIR
           MOVE "TMPDIR" TO SB-ENV-KEY
           MOVE 6 TO SB-ENV-KEYLEN
           PERFORM SB-ENV-ADD-PAIR
           MOVE "TMPPREFIX" TO SB-ENV-KEY
           MOVE 9 TO SB-ENV-KEYLEN
           MOVE SPACES TO SB-TXT
           MOVE SB-TMP1(1:SB-TMP1LEN) TO SB-TXT(1:SB-TMP1LEN)
           MOVE "/zsh" TO SB-TXT(SB-TMP1LEN + 1:4)
           COMPUTE SB-TXTLEN = SB-TMP1LEN + 4
           PERFORM SB-ENV-ADD-PAIR
           MOVE "LC_ALL" TO SB-ENV-KEY
           MOVE 6 TO SB-ENV-KEYLEN
           MOVE "en_US.UTF-8" TO SB-TXT
           MOVE 11 TO SB-TXTLEN
           PERFORM SB-ENV-ADD-PAIR
           MOVE "TERM" TO SB-ENV-KEY
           MOVE 4 TO SB-ENV-KEYLEN
           MOVE "dumb" TO SB-TXT
           MOVE 4 TO SB-TXTLEN
           PERFORM SB-ENV-ADD-PAIR
           MOVE "PAGER" TO SB-ENV-KEY
           MOVE 5 TO SB-ENV-KEYLEN
           MOVE "cat" TO SB-TXT
           MOVE 3 TO SB-TXTLEN
           PERFORM SB-ENV-ADD-PAIR
           MOVE "GIT_PAGER" TO SB-ENV-KEY
           MOVE 9 TO SB-ENV-KEYLEN
           PERFORM SB-ENV-ADD-PAIR
           MOVE "GIT_OPTIONAL_LOCKS" TO SB-ENV-KEY
           MOVE 18 TO SB-ENV-KEYLEN
           MOVE "0" TO SB-TXT
           MOVE 1 TO SB-TXTLEN
           PERFORM SB-ENV-ADD-PAIR
           MOVE "USER" TO SB-ENV-KEY
           MOVE 4 TO SB-ENV-KEYLEN
           MOVE SB-USER TO SB-TXT
           MOVE SB-USERLEN TO SB-TXTLEN
           PERFORM SB-ENV-ADD-PAIR
           CALL "sp_is_dir" USING SB-SDK SB-SDK-LEN SB-ISDIR
           IF SB-ISDIR = 1
              MOVE "SDKROOT" TO SB-ENV-KEY
              MOVE 7 TO SB-ENV-KEYLEN
              MOVE SB-SDK TO SB-TXT
              MOVE SB-SDK-LEN TO SB-TXTLEN
              PERFORM SB-ENV-ADD-PAIR
              MOVE "DEVELOPER_DIR" TO SB-ENV-KEY
              MOVE 13 TO SB-ENV-KEYLEN
              MOVE SB-DEVELOPER TO SB-TXT
              MOVE SB-DEVELOPER-LEN TO SB-TXTLEN
              PERFORM SB-ENV-ADD-PAIR
           END-IF
           EXIT.

       SB-SET-COMMAND-PATH.
           MOVE SPACES TO SB-COMMAND-PATH
           MOVE 1 TO SB-ARG-PTR
           STRING
             "/opt/homebrew/bin:" DELIMITED BY SIZE
             "/Library/Developer/CommandLineTools/usr/bin:"
               DELIMITED BY SIZE
             "/usr/bin:/bin:/usr/sbin:/sbin" DELIMITED BY SIZE
             INTO SB-COMMAND-PATH WITH POINTER SB-ARG-PTR
           END-STRING
           COMPUTE SB-COMMAND-PATHLEN = SB-ARG-PTR - 1
           EXIT.

       SB-BUILD-PATH.
           MOVE SPACES TO SB-ALLOW-DIR
           MOVE 0 TO SB-ALLOW-DIRLEN
           MOVE SPACES TO SB-USER-PATH
           ACCEPT SB-USER-PATH FROM ENVIRONMENT "PATH"
           MOVE 0 TO SB-USER-PATHLEN
           PERFORM VARYING SB-I FROM 4096 BY -1 UNTIL SB-I < 1 OR
              SB-USER-PATH(SB-I:1) NOT = SPACE
              CONTINUE
           END-PERFORM
           MOVE SB-I TO SB-USER-PATHLEN
           IF SB-USER-PATHLEN = 0
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO SB-UP-START
           PERFORM UNTIL SB-UP-START > SB-USER-PATHLEN + 1
              COMPUTE SB-UP-END = SB-USER-PATHLEN + 1
              PERFORM VARYING SB-J FROM SB-UP-START BY 1
                 UNTIL SB-J > SB-USER-PATHLEN
                 IF SB-USER-PATH(SB-J:1) = ":"
                    MOVE SB-J TO SB-UP-END
                    EXIT PERFORM
                 END-IF
              END-PERFORM
              COMPUTE SB-UP-SEGLEN = SB-UP-END - SB-UP-START
              IF SB-UP-SEGLEN > 0
                 MOVE SB-USER-PATH(SB-UP-START:SB-UP-SEGLEN)
                   TO SB-UP-SEG(1:SB-UP-SEGLEN)
                 IF SB-UP-SEG(1:1) = "/"
                    CALL "sp_realpath" USING SB-UP-SEG SB-UP-SEGLEN
                      SB-UP-REAL 4096 SB-UP-REALLEN
                    IF RETURN-CODE = 0
                       CALL "sp_is_dir" USING SB-UP-REAL SB-UP-REALLEN
                         SB-ISDIR
                       IF SB-ISDIR = 1
                          MOVE 0 TO SB-UP-PRESENT
                          PERFORM VARYING SB-J FROM 1 BY 1
                             UNTIL SB-J > SB-UP-REALLEN
                             IF SB-UP-REAL(SB-J:1) = ":"
                                MOVE 1 TO SB-UP-PRESENT
                             END-IF
                          END-PERFORM
                          IF SB-UP-PRESENT = 0
                             MOVE 0 TO SB-UP-WITHIN
                             PERFORM VARYING SB-J FROM 1 BY 1
                                UNTIL SB-J > SB-READ-COUNT
                                MOVE SB-UP-REAL TO SB-C1
                                MOVE SB-UP-REALLEN TO SB-C1LEN
                                MOVE SB-R-PATH(SB-J) TO SB-C2
                                MOVE SB-R-LEN(SB-J) TO SB-C2LEN
                                PERFORM SB-PATH-CONTAINS
                                IF SB-WITHIN = 1
                                   MOVE 1 TO SB-J
                                   EXIT PERFORM
                                END-IF
                             END-PERFORM
                             IF SB-WITHIN = 1
                                MOVE SB-UP-REAL(1:SB-UP-REALLEN)
                                  TO SB-ALLOW-DIR(SB-ALLOW-DIRLEN + 1:
                                     SB-UP-REALLEN)
                                ADD SB-UP-REALLEN TO SB-ALLOW-DIRLEN
                                MOVE ":" TO
                                  SB-ALLOW-DIR(SB-ALLOW-DIRLEN + 1:1)
                                ADD 1 TO SB-ALLOW-DIRLEN
                             END-IF
                          END-IF
                       END-IF
                    END-IF
                 END-IF
              END-IF
              IF SB-UP-END > SB-USER-PATHLEN
                 EXIT PERFORM
              END-IF
              COMPUTE SB-UP-START = SB-UP-END + 1
           END-PERFORM
           EXIT.

       SB-START-CHILD.
           MOVE 0 TO SB-SPAWNED
           CALL "sp_lead_lost" USING SB-LEAD-LOST
           IF SB-LEAD-LOST = 1
              MOVE 1 TO SB-CANCELLED
              MOVE 3 TO SB-END-KIND
              MOVE 0 TO SB-END-VAL
              EXIT PARAGRAPH
           END-IF
           CALL "sp_pipe" USING SB-PIPE-OUT RETURNING SB-RC
           IF SB-RC NOT = 0
              MOVE "exec_failed: pipe failed" TO SB-ERR
              MOVE 1 TO SB-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE SB-PO-FD(1) TO SB-OUT-RD
           MOVE SB-PO-FD(2) TO SB-OUT-WR
           MOVE SB-OUT-WR TO SB-ERR-WR
           CALL "sp_pipe" USING SB-PIPE-IN RETURNING SB-RC
           IF SB-RC NOT = 0
              PERFORM SB-CLOSE-RUN-FDS
              MOVE "exec_failed: pipe failed" TO SB-ERR
              MOVE 1 TO SB-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE SB-PI-FD(1) TO SB-IN-RD
           MOVE SB-PI-FD(2) TO SB-IN-WR
           CALL "sp_pipe" USING SB-PIPE-WAKE RETURNING SB-RC
           IF SB-RC NOT = 0
              PERFORM SB-CLOSE-RUN-FDS
              MOVE "exec_failed: pipe failed" TO SB-ERR
              MOVE 1 TO SB-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE SB-PW-FD(1) TO SB-WAKE-RD
           MOVE SB-PW-FD(2) TO SB-WAKE-WR
           MOVE 1 TO SB-OK
           CALL "sp_set_nonblock" USING SB-OUT-RD SB-OK
           CALL "sp_set_nonblock" USING SB-WAKE-RD SB-OK
           CALL "sp_set_nonblock" USING SB-WAKE-WR SB-OK
           CALL "sp_install_signals" USING SB-WAKE-WR
           MOVE SB-R-PATH(1) TO SB-CWD(1:SB-R-LEN(1))
           MOVE SB-R-LEN(1) TO SB-CWDLEN
           MOVE 1 TO SB-NEWPG
           CALL "sp_cancel_requested" USING SB-CANCELLED
           IF SB-CANCELLED = 0
              CALL "sp_lead_lost" USING SB-LEAD-LOST
              IF SB-LEAD-LOST = 1
                 MOVE 1 TO SB-CANCELLED
              END-IF
           END-IF
           IF SB-CANCELLED = 1
              PERFORM SB-CLOSE-RUN-FDS
              MOVE 3 TO SB-END-KIND
              MOVE 0 TO SB-END-VAL
              EXIT PARAGRAPH
           END-IF
           CALL "sp_spawn_confined" USING
             SB-PROFILE-PATH SB-PROFILE-PATHLEN
             SB-ARGV SB-ARGVLEN
             SB-ENV SB-ENVLEN
             SB-CWD SB-CWDLEN
             SB-IN-RD SB-OUT-WR SB-ERR-WR
             SB-NEWPG SB-PID
             RETURNING SB-SPAWN-RC
           CALL "sp_close" USING SB-IN-RD RETURNING SB-RC
           MOVE -1 TO SB-IN-RD
           CALL "sp_close" USING SB-OUT-WR RETURNING SB-RC
           MOVE -1 TO SB-OUT-WR
           IF SB-SPAWN-RC NOT = 0 OR SB-PID <= 0
              PERFORM SB-CLOSE-RUN-FDS
              MOVE SPACES TO SB-ERR
              STRING "sandbox_unavailable: start the command failed"
                DELIMITED BY SIZE INTO SB-ERR
              END-STRING
              MOVE 1 TO SB-FAIL
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO SB-SPAWNED
           CALL "sp_cancel_requested" USING SB-CANCELLED
           IF SB-CANCELLED = 0
              CALL "sp_lead_lost" USING SB-LEAD-LOST
              IF SB-LEAD-LOST = 1
                 MOVE 1 TO SB-CANCELLED
              END-IF
           END-IF
           IF SB-CANCELLED = 1
              CALL "sp_kill" USING SB-PID SB-SIGKILL
              COMPUTE SB-SIG = 0 - SB-PID
              CALL "sp_kill" USING SB-SIG SB-SIGKILL
              MOVE 0 TO SB-WAIT-OPT
              CALL "sp_wait4_usage" USING SB-PID SB-WAIT-OPT
                SB-WAIT-STATUS SB-USER-US SB-SYSTEM-US
                SB-MAXRSS SB-HAVE-USAGE RETURNING SB-WAIT-RC
              IF SB-WAIT-RC > 0
                 MOVE 1 TO SB-CHILD-DONE
              END-IF
              MOVE 3 TO SB-END-KIND
              MOVE 1 TO SB-END-VAL
              EXIT PARAGRAPH
           END-IF
           EXIT.

       SB-CLOSE-RUN-FDS.
           IF SB-OUT-RD >= 0
              CALL "sp_close" USING SB-OUT-RD
              MOVE -1 TO SB-OUT-RD
           END-IF
           IF SB-OUT-WR >= 0
              CALL "sp_close" USING SB-OUT-WR
              MOVE -1 TO SB-OUT-WR
           END-IF
           IF SB-IN-RD >= 0
              CALL "sp_close" USING SB-IN-RD
              MOVE -1 TO SB-IN-RD
           END-IF
           IF SB-IN-WR >= 0
              CALL "sp_close" USING SB-IN-WR
              MOVE -1 TO SB-IN-WR
           END-IF
           IF SB-WAKE-RD >= 0
              CALL "sp_close" USING SB-WAKE-RD
              MOVE -1 TO SB-WAKE-RD
           END-IF
           IF SB-WAKE-WR >= 0
              CALL "sp_close" USING SB-WAKE-WR
              MOVE -1 TO SB-WAKE-WR
           END-IF
           EXIT.

       SB-WATCH-CHILD.
           COMPUTE SB-VAL = SB-TIMEOUT-S * 1000
           IF SB-LIMIT-MS > SB-VAL
              MOVE SB-VAL TO SB-LIMIT-MS
           END-IF
           CALL "sp_now_ms" USING SB-DEADLINE
           ADD SB-LIMIT-MS TO SB-DEADLINE
           PERFORM UNTIL SB-CHILD-DONE = 1
              CALL "sp_cancel_requested" USING SB-CANCELLED
              IF SB-CANCELLED = 1
                 EXIT PERFORM
              END-IF
              CALL "sp_lead_lost" USING SB-LEAD-LOST
              IF SB-LEAD-LOST = 1
                 MOVE 1 TO SB-CANCELLED
                 EXIT PERFORM
              END-IF
              CALL "sp_now_ms" USING SB-NOW
              IF SB-NOW >= SB-DEADLINE
                 MOVE 1 TO SB-TIMEDOUT
                 EXIT PERFORM
              END-IF
              COMPUTE SB-REMAIN = SB-DEADLINE - SB-NOW
              IF SB-REMAIN > 50
                 MOVE 50 TO SB-POLLMS
              ELSE
                 MOVE SB-REMAIN TO SB-POLLMS
              END-IF
              MOVE 0 TO SB-POLL-N
              ADD 1 TO SB-POLL-N
              MOVE SB-WAKE-RD TO SB-PFD(SB-POLL-N)
              MOVE 1 TO SB-PEV(SB-POLL-N)
              MOVE 0 TO SB-PREV(SB-POLL-N)
              IF SB-OUT-CLOSED = 0
                 ADD 1 TO SB-POLL-N
                 MOVE SB-OUT-RD TO SB-PFD(SB-POLL-N)
                 MOVE 1 TO SB-PEV(SB-POLL-N)
                 MOVE 0 TO SB-PREV(SB-POLL-N)
              END-IF
              CALL "sp_poll" USING SB-PFDS SB-PEVS SB-POLL-N
                SB-POLLMS SB-PREVS RETURNING SB-POLL-RC
              IF SB-POLL-RC > 0
                 PERFORM VARYING SB-POLL-I FROM 1 BY 1
                    UNTIL SB-POLL-I > SB-POLL-N
                    IF SB-PREV(SB-POLL-I) NOT = 0
                       IF SB-PFD(SB-POLL-I) = SB-WAKE-RD
                          PERFORM SB-DRAIN-WAKE
                       END-IF
                       IF SB-PFD(SB-POLL-I) = SB-OUT-RD
                          PERFORM SB-READ-OUTPUT
                       END-IF
                    END-IF
                 END-PERFORM
              END-IF
              MOVE 1 TO SB-WAIT-OPT
              CALL "sp_wait4_usage" USING SB-PID SB-WAIT-OPT
                SB-WAIT-STATUS SB-USER-US SB-SYSTEM-US
                SB-MAXRSS SB-HAVE-USAGE RETURNING SB-WAIT-RC
              IF SB-WAIT-RC > 0
                 MOVE 1 TO SB-CHILD-DONE
                 EXIT PERFORM
              END-IF
              IF SB-WAIT-RC < 0
                 MOVE 1 TO SB-CHILD-DONE
                 EXIT PERFORM
              END-IF
           END-PERFORM
           EXIT.

       SB-DRAIN-WAKE.
           MOVE 256 TO SB-DRAIN-LEN
           PERFORM UNTIL SB-DRAIN-LEN <= 0
              MOVE 256 TO SB-DRAIN-LEN
              CALL "sp_read" USING SB-WAKE-RD SB-DRAIN-BUF
                SB-DRAIN-LEN RETURNING SB-DRAIN-RC
              IF SB-DRAIN-RC <= 0
                 EXIT PERFORM
              END-IF
           END-PERFORM
           EXIT.

       SB-READ-OUTPUT.
           MOVE 0 TO SB-READ-LOOP
           PERFORM UNTIL SB-READ-LOOP = 1
              MOVE 65536 TO SB-READ-LEN
              CALL "sp_read" USING SB-OUT-RD SB-READ-BUF
                SB-READ-LEN RETURNING SB-READ-RC
              IF SB-READ-RC > 0
                 MOVE SB-READ-RC TO SB-CHUNK-LEN
                 PERFORM SB-PUSH-OUTPUT
              ELSE
                 IF SB-READ-RC = 0
                    MOVE 1 TO SB-OUT-CLOSED
                 END-IF
                 MOVE 1 TO SB-READ-LOOP
              END-IF
           END-PERFORM
           EXIT.

       SB-PUSH-OUTPUT.
           ADD SB-CHUNK-LEN TO SB-TOTAL
           COMPUTE SB-HEAD-CAP = SB-MAX-OUTPUT / 2
           COMPUTE SB-TAIL-CAP = SB-MAX-OUTPUT - SB-HEAD-CAP
           MOVE 0 TO SB-FIRST-LEN
           IF SB-HEADLEN < SB-HEAD-CAP
              COMPUTE SB-FIRST-LEN = SB-HEAD-CAP - SB-HEADLEN
              IF SB-FIRST-LEN > SB-CHUNK-LEN
                 MOVE SB-CHUNK-LEN TO SB-FIRST-LEN
              END-IF
              IF SB-FIRST-LEN > 0
                 MOVE SB-READ-BUF(1:SB-FIRST-LEN)
                   TO SB-HEAD(SB-HEADLEN + 1:SB-FIRST-LEN)
                 ADD SB-FIRST-LEN TO SB-HEADLEN
              END-IF
           END-IF
           COMPUTE SB-REST-LEN = SB-CHUNK-LEN - SB-FIRST-LEN
           IF SB-REST-LEN > 0
              COMPUTE SB-REST-OFF = SB-FIRST-LEN + 1
              IF SB-REST-LEN > SB-TAIL-CAP
                 COMPUTE SB-REST-OFF = SB-REST-OFF +
                   (SB-REST-LEN - SB-TAIL-CAP)
                 MOVE SB-TAIL-CAP TO SB-REST-LEN
              END-IF
              IF SB-TAILLEN + SB-REST-LEN > SB-TAIL-CAP
                 COMPUTE SB-OVERFLOW = SB-TAILLEN + SB-REST-LEN
                   - SB-TAIL-CAP
                 IF SB-OVERFLOW > 0
                    IF SB-TAILLEN > SB-OVERFLOW
                       COMPUTE SB-KEEP-LEN = SB-TAILLEN - SB-OVERFLOW
                       MOVE SB-TAIL(SB-OVERFLOW + 1:SB-KEEP-LEN)
                         TO SB-SHIFT-BUF(1:SB-KEEP-LEN)
                       MOVE SB-SHIFT-BUF(1:SB-KEEP-LEN)
                         TO SB-TAIL(1:SB-KEEP-LEN)
                       MOVE SB-KEEP-LEN TO SB-TAILLEN
                    ELSE
                       MOVE 0 TO SB-TAILLEN
                    END-IF
                 END-IF
              END-IF
              MOVE SB-READ-BUF(SB-REST-OFF:SB-REST-LEN)
                TO SB-TAIL(SB-TAILLEN + 1:SB-REST-LEN)
              ADD SB-REST-LEN TO SB-TAILLEN
           END-IF
           EXIT.

       SB-TEARDOWN-CHILD.
           IF SB-CHILD-DONE NOT = 1
              CALL "sp_kill" USING SB-PID SB-SIGKILL
              COMPUTE SB-SIG = 0 - SB-PID
              CALL "sp_kill" USING SB-SIG SB-SIGKILL
              MOVE 0 TO SB-WAIT-OPT
              CALL "sp_wait4_usage" USING SB-PID SB-WAIT-OPT
                SB-WAIT-STATUS SB-USER-US SB-SYSTEM-US
                SB-MAXRSS SB-HAVE-USAGE RETURNING SB-WAIT-RC
              IF SB-WAIT-RC > 0
                 MOVE 1 TO SB-CHILD-DONE
              END-IF
           ELSE
              COMPUTE SB-SIG = 0 - SB-PID
              CALL "sp_kill" USING SB-SIG SB-SIGKILL
           END-IF
           CALL "sp_mark_end_all" USING SB-MARK SB-OTHER
             SB-ERRBUF SB-ERRMAX RETURNING SB-RC
           IF SB-RC NOT = 0
              MOVE SPACES TO SB-LEFT
              MOVE 0 TO SB-LEFTLEN
              PERFORM VARYING SB-J FROM 512 BY -1 UNTIL SB-J < 1 OR
                 SB-ERRBUF(SB-J:1) NOT = SPACE
                 CONTINUE
              END-PERFORM
              IF SB-J > 0
                 MOVE SB-ERRBUF(1:SB-J) TO SB-LEFT(1:SB-J)
                 MOVE SB-J TO SB-LEFTLEN
              END-IF
           END-IF
           IF SB-OUT-CLOSED = 0
              PERFORM VARYING SB-J FROM 1 BY 1 UNTIL SB-J > 16
                 MOVE 65536 TO SB-READ-LEN
                 CALL "sp_read" USING SB-OUT-RD SB-READ-BUF
                   SB-READ-LEN RETURNING SB-READ-RC
                 IF SB-READ-RC > 0
                    MOVE SB-READ-RC TO SB-CHUNK-LEN
                    PERFORM SB-PUSH-OUTPUT
                 ELSE
                    EXIT PERFORM
                 END-IF
              END-PERFORM
           END-IF
           PERFORM SB-CLOSE-RUN-FDS
           EXIT.

       SB-RENDER-OUTPUT.
           MOVE SPACES TO SB-OUT SB-MARKER
           MOVE 0 TO SB-OUTLEN
           IF SB-HEADLEN > 0
              MOVE SB-HEAD(1:SB-HEADLEN) TO SB-OUT(1:SB-HEADLEN)
              MOVE SB-HEADLEN TO SB-OUTLEN
           END-IF
           COMPUTE SB-OMITTED = SB-TOTAL - (SB-HEADLEN + SB-TAILLEN)
           IF SB-OMITTED > 0
              MOVE SB-OMITTED TO SB-VAL
              PERFORM SB-FMT-NUMBER
              MOVE SPACES TO SB-MARKER
              MOVE 1 TO SB-MARKER-PTR
              STRING X"0A" "[" FUNCTION TRIM(SB-FMT-S)
                " bytes omitted]" X"0A"
                DELIMITED BY SIZE INTO SB-MARKER
                WITH POINTER SB-MARKER-PTR
              END-STRING
              COMPUTE SB-MARKERLEN = SB-MARKER-PTR - 1
              MOVE SB-MARKER(1:SB-MARKERLEN)
                TO SB-OUT(SB-OUTLEN + 1:SB-MARKERLEN)
              ADD SB-MARKERLEN TO SB-OUTLEN
           END-IF
           IF SB-TAILLEN > 0
              MOVE SB-TAIL(1:SB-TAILLEN)
                TO SB-OUT(SB-OUTLEN + 1:SB-TAILLEN)
              ADD SB-TAILLEN TO SB-OUTLEN
           END-IF
           EXIT.

       SB-DETERMINE-END.
           IF SB-TIMEDOUT = 1
              MOVE 2 TO SB-END-KIND
              MOVE 0 TO SB-END-VAL
           ELSE
              IF SB-CANCELLED = 1
                 MOVE 3 TO SB-END-KIND
                 IF SB-SPAWNED = 1
                    MOVE 1 TO SB-END-VAL
                 ELSE
                    MOVE 0 TO SB-END-VAL
                 END-IF
              ELSE
                 CALL "sp_term_signal" USING SB-WAIT-STATUS SB-SIG
                 IF SB-SIG > 0
                    MOVE 1 TO SB-END-KIND
                    MOVE SB-SIG TO SB-END-VAL
                 ELSE
                    CALL "sp_exit_code" USING SB-WAIT-STATUS SB-CODE
                    MOVE 0 TO SB-END-KIND
                    MOVE SB-CODE TO SB-END-VAL
                 END-IF
              END-IF
           END-IF
           IF SB-HAVE-USAGE = 1
              MOVE 1 TO SB-USED-PRESENT
              IF SB-TIMEDOUT = 1 OR SB-CANCELLED = 1
                 MOVE 0 TO SB-RSS-PRESENT
              ELSE
                 MOVE 1 TO SB-RSS-PRESENT
              END-IF
           END-IF
           EXIT.

       SB-CHECK-STARTED.
           IF SB-TIMEDOUT = 1 OR SB-CANCELLED = 1
              EXIT PARAGRAPH
           END-IF
           CALL "sp_file_exists" USING SB-SENTINEL SB-SENTINELEN
             SB-EXISTS2 RETURNING SB-RC
           IF SB-EXISTS2 = 1
              EXIT PARAGRAPH
           END-IF
           IF SB-END-KIND = 0
              PERFORM SB-FIND-FIRST-LINE
              MOVE SPACES TO SB-ERR
              MOVE SB-END-VAL TO SB-VAL
              PERFORM SB-FMT-NUMBER
              IF SB-FIRST-LINELEN > 0
                 STRING "sandbox_unavailable: macOS sandbox failed "
                   "to start command (exit "
                   FUNCTION TRIM(SB-FMT-S) ": "
                   FUNCTION TRIM(SB-FIRST-LINE) ")"
                   DELIMITED BY SIZE INTO SB-ERR
                 END-STRING
              ELSE
                 STRING "sandbox_unavailable: macOS sandbox failed "
                   "to start command (exit "
                   FUNCTION TRIM(SB-FMT-S) ")"
                   DELIMITED BY SIZE INTO SB-ERR
                 END-STRING
              END-IF
           ELSE
              MOVE SPACES TO SB-ERR
              MOVE SB-END-VAL TO SB-VAL
              PERFORM SB-FMT-NUMBER
              STRING "sandbox_unavailable: macOS sandbox terminated "
                "by signal " FUNCTION TRIM(SB-FMT-S)
                " before starting command"
                DELIMITED BY SIZE INTO SB-ERR
              END-STRING
           END-IF
           EXIT.

       SB-FIND-FIRST-LINE.
           MOVE SPACES TO SB-FIRST-LINE
           MOVE 0 TO SB-FIRST-LINELEN
           MOVE 1 TO SB-LINE-START
           PERFORM UNTIL SB-LINE-START > SB-OUTLEN
              COMPUTE SB-LINE-END = SB-OUTLEN + 1
              PERFORM VARYING SB-J FROM SB-LINE-START BY 1
                 UNTIL SB-J > SB-OUTLEN
                 IF SB-OUT(SB-J:1) = X"0A"
                    MOVE SB-J TO SB-LINE-END
                    EXIT PERFORM
                 END-IF
              END-PERFORM
              MOVE SB-LINE-START TO SB-TRIM-START
              PERFORM UNTIL SB-TRIM-START >= SB-LINE-END OR
                 SB-OUT(SB-TRIM-START:1) NOT = SPACE
                 ADD 1 TO SB-TRIM-START
              END-PERFORM
              MOVE SB-LINE-END TO SB-TRIM-END
              PERFORM UNTIL SB-TRIM-END <= SB-TRIM-START OR
                 SB-OUT(SB-TRIM-END - 1:1) NOT = SPACE
                 SUBTRACT 1 FROM SB-TRIM-END
              END-PERFORM
              IF SB-TRIM-END > SB-TRIM-START
                 COMPUTE SB-FIRST-LINELEN = SB-TRIM-END - SB-TRIM-START
                 IF SB-FIRST-LINELEN > 512
                    MOVE 512 TO SB-FIRST-LINELEN
                 END-IF
                 MOVE SB-OUT(SB-TRIM-START:SB-FIRST-LINELEN)
                   TO SB-FIRST-LINE(1:SB-FIRST-LINELEN)
                 EXIT PARAGRAPH
              END-IF
              COMPUTE SB-LINE-START = SB-LINE-END + 1
           END-PERFORM
           EXIT.

       SB-CHECK-TMP-PROTECTED.
           MOVE SB-TMP1 TO SB-C1
           MOVE SB-TMP1LEN TO SB-C1LEN
           PERFORM SB-CONTAINS-PROTECTED
           EXIT.

       SB-CONTAINS-PROTECTED.
           MOVE 0 TO SB-PROTECTED SB-LIST-ERR
           MOVE 1 TO SB-STACK-TOP
           MOVE SB-C1(1:SB-C1LEN) TO SB-S-PATH(1)(1:SB-C1LEN)
           MOVE SB-C1LEN TO SB-S-LEN(1)
           PERFORM UNTIL SB-STACK-TOP = 0 OR SB-PROTECTED = 1
              MOVE SB-S-PATH(SB-STACK-TOP)(1:SB-S-LEN(SB-STACK-TOP))
                TO SB-PATH1(1:SB-S-LEN(SB-STACK-TOP))
              MOVE SB-S-LEN(SB-STACK-TOP) TO SB-PATH1LEN
              SUBTRACT 1 FROM SB-STACK-TOP
              CALL "sp_list_dir" USING SB-PATH1 SB-PATH1LEN
                SB-DIRBUF SB-DIRBUFMAX SB-DIRBUFLEN SB-DIRCOUNT
                RETURNING SB-RC
              IF SB-RC NOT = 0
                 MOVE 1 TO SB-PROTECTED
                 EXIT PARAGRAPH
              END-IF
              MOVE 1 TO SB-DIROFF
              PERFORM UNTIL SB-DIROFF > SB-DIRBUFLEN OR
                 SB-PROTECTED = 1
                 MOVE SB-DIRBUF(SB-DIROFF:1) TO SB-ENTRY-TYPE
                 ADD 1 TO SB-DIROFF
                 MOVE 0 TO SB-NAMELEN
                 PERFORM UNTIL SB-DIROFF > SB-DIRBUFLEN OR
                    SB-DIRBUF(SB-DIROFF:1) = X"00"
                    IF SB-NAMELEN < 1024
                       ADD 1 TO SB-NAMELEN
                       MOVE SB-DIRBUF(SB-DIROFF:1)
                         TO SB-NAME(SB-NAMELEN:1)
                    END-IF
                    ADD 1 TO SB-DIROFF
                 END-PERFORM
                 IF SB-DIROFF <= SB-DIRBUFLEN
                    ADD 1 TO SB-DIROFF
                 END-IF
                 PERFORM SB-IS-PROTECTED
                 IF SB-PROTECTED = 1
                    EXIT PARAGRAPH
                 END-IF
                 IF SB-ENTRY-TYPE = "D"
                    IF SB-STACK-TOP >= 64
                       MOVE 1 TO SB-PROTECTED
                       EXIT PARAGRAPH
                    END-IF
                    ADD 1 TO SB-STACK-TOP
                    MOVE SB-PATH1(1:SB-PATH1LEN)
                      TO SB-S-PATH(SB-STACK-TOP)(1:SB-PATH1LEN)
                    MOVE "/" TO
                      SB-S-PATH(SB-STACK-TOP)(SB-PATH1LEN + 1:1)
                    MOVE SB-NAME(1:SB-NAMELEN)
                      TO SB-S-PATH(SB-STACK-TOP)(
                         SB-PATH1LEN + 2:SB-NAMELEN)
                    COMPUTE SB-S-LEN(SB-STACK-TOP) =
                       SB-PATH1LEN + 1 + SB-NAMELEN
                 END-IF
              END-PERFORM
           END-PERFORM
           EXIT.

       SB-IS-PROTECTED.
           MOVE 0 TO SB-PROTECTED
           MOVE 0 TO SB-PROTECT-FLAG
           MOVE SPACES TO SB-LOWER
           MOVE SB-NAMELEN TO SB-LOWERLEN
           IF SB-NAMELEN > 0
              MOVE FUNCTION LOWER-CASE(SB-NAME(1:SB-NAMELEN))
                TO SB-LOWER(1:SB-NAMELEN)
           END-IF
           IF SB-LOWERLEN >= 4 AND
              SB-LOWER(SB-LOWERLEN - 3:4) = ".git"
              MOVE 1 TO SB-PROTECTED
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING SB-I FROM 1 BY 1 UNTIL SB-I > 16
              MOVE SPACES TO SB-WORD-TRIM
              MOVE SB-PN(SB-I) TO SB-WORD-TRIM
              MOVE 0 TO SB-WORD-TRIMLEN
              PERFORM VARYING SB-J FROM 16 BY -1 UNTIL SB-J < 1 OR
                 SB-WORD-TRIM(SB-J:1) NOT = SPACE
                 CONTINUE
              END-PERFORM
              MOVE SB-J TO SB-WORD-TRIMLEN
              IF SB-WORD-TRIMLEN = SB-LOWERLEN AND
                 SB-WORD-TRIM(1:SB-WORD-TRIMLEN) =
                 SB-LOWER(1:SB-LOWERLEN)
                 MOVE 1 TO SB-PROTECTED
                 EXIT PARAGRAPH
              END-IF
           END-PERFORM
           PERFORM SB-IS-SECRET
           IF SB-SECRET-FLAG = 1
              MOVE 1 TO SB-PROTECTED
           END-IF
           EXIT.

       SB-IS-SECRET.
           MOVE 0 TO SB-SECRET-FLAG
           IF SB-LOWERLEN = 7 AND SB-LOWER(1:7) = ".docker"
              MOVE 1 TO SB-SECRET-FLAG
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO SB-BARE-START
           PERFORM UNTIL SB-BARE-START > SB-LOWERLEN
              IF SB-LOWER(SB-BARE-START:1) = "." OR
                 SB-LOWER(SB-BARE-START:1) = "#"
                 ADD 1 TO SB-BARE-START
              ELSE
                 EXIT PERFORM
              END-IF
           END-PERFORM
           COMPUTE SB-PREFIX-LEN = SB-BARE-START - 1
           MOVE 0 TO SB-HAS-PERIOD
           IF SB-PREFIX-LEN > 0 AND
              SB-LOWER(SB-PREFIX-LEN:1) = "."
              MOVE 1 TO SB-HAS-PERIOD
           END-IF
           IF SB-BARE-START <= SB-LOWERLEN
              COMPUTE SB-RESTLEN = SB-LOWERLEN - SB-BARE-START + 1
              MOVE SB-LOWER(SB-BARE-START:SB-RESTLEN)
                TO SB-REST(1:SB-RESTLEN)
           ELSE
              MOVE 0 TO SB-RESTLEN
           END-IF
           IF SB-HAS-PERIOD = 1
              PERFORM VARYING SB-I FROM 1 BY 1 UNTIL SB-I > 8
                 MOVE SPACES TO SB-WORD-TRIM
                 MOVE SB-SF(SB-I) TO SB-WORD-TRIM
                 MOVE 0 TO SB-WORD-TRIMLEN
                 PERFORM VARYING SB-J FROM 24 BY -1 UNTIL SB-J < 1 OR
                    SB-WORD-TRIM(SB-J:1) NOT = SPACE
                    CONTINUE
                 END-PERFORM
                 MOVE SB-J TO SB-WORD-TRIMLEN
                 MOVE SB-WORD-TRIM(1:SB-WORD-TRIMLEN)
                   TO SB-WORD(1:SB-WORD-TRIMLEN)
                 MOVE SB-WORD-TRIMLEN TO SB-WORDLEN
                 MOVE 1 TO SB-NEED-BOUNDARY
                 PERFORM SB-REST-STARTS-WORD
                 IF SB-MATCH = 1
                    MOVE 1 TO SB-SECRET-FLAG
                    EXIT PARAGRAPH
                 END-IF
              END-PERFORM
           END-IF
           IF SB-LOWERLEN > 1 AND SB-LOWER(1:1) = "."
              COMPUTE SB-RESTLEN = SB-LOWERLEN - 1
              MOVE SB-LOWER(2:SB-RESTLEN) TO SB-REST(1:SB-RESTLEN)
              PERFORM VARYING SB-I FROM 1 BY 1 UNTIL SB-I > 5
                 MOVE SPACES TO SB-WORD-TRIM
                 MOVE SB-SFD(SB-I) TO SB-WORD-TRIM
                 MOVE 0 TO SB-WORD-TRIMLEN
                 PERFORM VARYING SB-J FROM 16 BY -1 UNTIL SB-J < 1 OR
                    SB-WORD-TRIM(SB-J:1) NOT = SPACE
                    CONTINUE
                 END-PERFORM
                 MOVE SB-J TO SB-WORD-TRIMLEN
                 MOVE SB-WORD-TRIM(1:SB-WORD-TRIMLEN)
                   TO SB-WORD(1:SB-WORD-TRIMLEN)
                 MOVE SB-WORD-TRIMLEN TO SB-WORDLEN
                 MOVE 0 TO SB-NEED-BOUNDARY
                 PERFORM SB-REST-STARTS-WORD
                 IF SB-MATCH = 1
                    MOVE SB-AFTER TO SB-REST
                    MOVE SB-AFTERLEN TO SB-RESTLEN
                    PERFORM SB-IS-COPY
                    IF SB-MATCH = 1
                       MOVE 1 TO SB-SECRET-FLAG
                       EXIT PARAGRAPH
                    END-IF
                 END-IF
              END-PERFORM
           END-IF
           MOVE SB-LOWER TO SB-REST
           MOVE SB-LOWERLEN TO SB-RESTLEN
           MOVE "keychains" TO SB-WORD
           MOVE 9 TO SB-WORDLEN
           MOVE 0 TO SB-NEED-BOUNDARY
           PERFORM SB-REST-STARTS-WORD
           IF SB-MATCH = 1
              MOVE SB-AFTER TO SB-REST
              MOVE SB-AFTERLEN TO SB-RESTLEN
              PERFORM SB-IS-COPY
              IF SB-MATCH = 1
                 MOVE 1 TO SB-SECRET-FLAG
                 EXIT PARAGRAPH
              END-IF
           END-IF
           MOVE 0 TO SB-DOT-IDX
           PERFORM VARYING SB-I FROM 1 BY 1 UNTIL SB-I > SB-LOWERLEN
              IF SB-LOWER(SB-I:1) = "."
                 MOVE SB-I TO SB-DOT-IDX
                 COMPUTE SB-RESTLEN = SB-LOWERLEN - SB-I
                 IF SB-RESTLEN > 0
                    MOVE SB-LOWER(SB-I + 1:SB-RESTLEN)
                      TO SB-REST(1:SB-RESTLEN)
                    PERFORM VARYING SB-J FROM 1 BY 1 UNTIL SB-J > 4
                       MOVE SPACES TO SB-WORD-TRIM
                       MOVE SB-SE(SB-J) TO SB-WORD-TRIM
                       MOVE 0 TO SB-WORD-TRIMLEN
                       PERFORM VARYING SB-KK FROM 16 BY -1 UNTIL
                          SB-KK < 1 OR
                          SB-WORD-TRIM(SB-KK:1) NOT = SPACE
                          CONTINUE
                       END-PERFORM
                       MOVE SB-KK TO SB-WORD-TRIMLEN
                       MOVE SB-WORD-TRIM(1:SB-WORD-TRIMLEN)
                         TO SB-WORD(1:SB-WORD-TRIMLEN)
                       MOVE SB-WORD-TRIMLEN TO SB-WORDLEN
                       MOVE 0 TO SB-NEED-BOUNDARY
                       PERFORM SB-REST-STARTS-WORD
                       IF SB-MATCH = 1
                          MOVE SB-AFTER TO SB-REST
                          MOVE SB-AFTERLEN TO SB-RESTLEN
                          PERFORM SB-IS-COPY
                          IF SB-MATCH = 1
                             MOVE 1 TO SB-SECRET-FLAG
                             EXIT PARAGRAPH
                          END-IF
                       END-IF
                    END-PERFORM
                 END-IF
              END-IF
           END-PERFORM
           MOVE SB-LOWER TO SB-REST
           MOVE SB-LOWERLEN TO SB-RESTLEN
           MOVE 1 TO SB-BARE-START
           PERFORM UNTIL SB-BARE-START > SB-RESTLEN
              IF SB-REST(SB-BARE-START:1) = "." OR
                 SB-REST(SB-BARE-START:1) = "#"
                 ADD 1 TO SB-BARE-START
              ELSE
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF SB-BARE-START <= SB-RESTLEN
              MOVE SB-REST(SB-BARE-START:SB-RESTLEN - SB-BARE-START + 1)
                TO SB-REST
              COMPUTE SB-RESTLEN = SB-RESTLEN - SB-BARE-START + 1
           ELSE
              MOVE 0 TO SB-RESTLEN
           END-IF
           IF SB-RESTLEN >= 3 AND SB-REST(1:3) = "id_"
              COMPUTE SB-AFTERLEN = SB-RESTLEN - 3
              MOVE SB-REST(4:SB-AFTERLEN) TO SB-AFTER(1:SB-AFTERLEN)
              MOVE SB-AFTER TO SB-REST
              MOVE SB-AFTERLEN TO SB-RESTLEN
              MOVE 0 TO SB-KEY-FLAG
              PERFORM VARYING SB-I FROM 1 BY 1 UNTIL SB-I > 4
                 MOVE SPACES TO SB-WORD-TRIM
                 MOVE SB-SK(SB-I) TO SB-WORD-TRIM
                 MOVE 0 TO SB-WORD-TRIMLEN
                 PERFORM VARYING SB-J FROM 16 BY -1 UNTIL SB-J < 1 OR
                    SB-WORD-TRIM(SB-J:1) NOT = SPACE
                    CONTINUE
                 END-PERFORM
                 MOVE SB-J TO SB-WORD-TRIMLEN
                 MOVE SB-WORD-TRIM(1:SB-WORD-TRIMLEN)
                   TO SB-WORD(1:SB-WORD-TRIMLEN)
                 MOVE SB-WORD-TRIMLEN TO SB-WORDLEN
                 MOVE 1 TO SB-NEED-BOUNDARY
                 PERFORM SB-REST-STARTS-WORD
                 IF SB-MATCH = 1
                    MOVE 1 TO SB-KEY-FLAG
                    EXIT PERFORM
                 END-IF
              END-PERFORM
              IF SB-KEY-FLAG = 1
                 MOVE 0 TO SB-PUBLIC
                 IF SB-LOWERLEN >= 4 AND
                    SB-LOWER(SB-LOWERLEN - 3:4) = ".pub"
                    MOVE 1 TO SB-PUBLIC
                 END-IF
                 IF SB-PUBLIC = 0
                    MOVE 1 TO SB-SECRET-FLAG
                    EXIT PARAGRAPH
                 END-IF
              END-IF
           END-IF
           EXIT.

       SB-REST-STARTS-WORD.
           MOVE 0 TO SB-MATCH
           MOVE 0 TO SB-AFTER-PRESENT
           MOVE 0 TO SB-AFTERLEN
           IF SB-RESTLEN < SB-WORDLEN
              EXIT PARAGRAPH
           END-IF
           IF SB-REST(1:SB-WORDLEN) NOT = SB-WORD(1:SB-WORDLEN)
              EXIT PARAGRAPH
           END-IF
           COMPUTE SB-AFTERLEN = SB-RESTLEN - SB-WORDLEN
           IF SB-AFTERLEN > 0
              MOVE SB-REST(SB-WORDLEN + 1:SB-AFTERLEN)
                TO SB-AFTER(1:SB-AFTERLEN)
           END-IF
           IF SB-NEED-BOUNDARY = 1 AND SB-AFTERLEN > 0
              MOVE SB-AFTER(1:1) TO SB-CH
              MOVE FUNCTION ORD(SB-CH) TO SB-ORD
              IF SB-ORD >= 97 AND SB-ORD <= 122
                 EXIT PARAGRAPH
              END-IF
           END-IF
           MOVE 1 TO SB-MATCH
           EXIT.

       SB-IS-COPY.
           MOVE 0 TO SB-MATCH
           IF SB-RESTLEN = 0
              MOVE 1 TO SB-MATCH
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO SB-SUB-PRESENT
           IF SB-REST(1:1) = "-" OR SB-REST(1:1) = "." OR
              SB-REST(1:1) = "_" OR SB-REST(1:1) = " "
              MOVE 1 TO SB-SUB-PRESENT
              COMPUTE SB-SUBLEN = SB-RESTLEN - 1
              IF SB-SUBLEN > 0
                 MOVE SB-REST(2:SB-SUBLEN) TO SB-SUB(1:SB-SUBLEN)
              END-IF
           ELSE
              MOVE SB-REST TO SB-SUB
              MOVE SB-RESTLEN TO SB-SUBLEN
           END-IF
           MOVE 0 TO SB-AFTER-PRESENT
           IF SB-SUBLEN > 0 AND
              (SB-SUB(1:1) = "~" OR SB-SUB(1:1) = "#")
              MOVE 1 TO SB-AFTER-PRESENT
              COMPUTE SB-AFTERLEN = SB-SUBLEN - 1
              IF SB-AFTERLEN > 0
                 MOVE SB-SUB(2:SB-AFTERLEN) TO SB-AFTER(1:SB-AFTERLEN)
              END-IF
           END-IF
           IF SB-AFTER-PRESENT = 0 AND SB-SUB-PRESENT = 1
              PERFORM VARYING SB-I FROM 1 BY 1 UNTIL SB-I > 15
                 MOVE SPACES TO SB-WORD-TRIM
                 MOVE SB-CM(SB-I) TO SB-WORD-TRIM
                 MOVE 0 TO SB-WORD-TRIMLEN
                 PERFORM VARYING SB-J FROM 16 BY -1 UNTIL SB-J < 1 OR
                    SB-WORD-TRIM(SB-J:1) NOT = SPACE
                    CONTINUE
                 END-PERFORM
                 MOVE SB-J TO SB-WORD-TRIMLEN
                 MOVE SB-SUB TO SB-REST
                 MOVE SB-SUBLEN TO SB-RESTLEN
                 MOVE SB-WORD-TRIM(1:SB-WORD-TRIMLEN)
                   TO SB-WORD(1:SB-WORD-TRIMLEN)
                 MOVE SB-WORD-TRIMLEN TO SB-WORDLEN
                 MOVE 1 TO SB-NEED-BOUNDARY
                 PERFORM SB-REST-STARTS-WORD
                 IF SB-MATCH = 1
                    MOVE 1 TO SB-AFTER-PRESENT
                    EXIT PERFORM
                 END-IF
              END-PERFORM
              IF SB-AFTER-PRESENT = 0 AND SB-SUBLEN > 0
                 MOVE SB-SUB(1:1) TO SB-CH
                 MOVE FUNCTION ORD(SB-CH) TO SB-ORD
                 IF SB-ORD >= 48 AND SB-ORD <= 57
                    MOVE 1 TO SB-AFTER-PRESENT
                    COMPUTE SB-AFTERLEN = SB-SUBLEN - 1
                    IF SB-AFTERLEN > 0
                       MOVE SB-SUB(2:SB-AFTERLEN)
                         TO SB-AFTER(1:SB-AFTERLEN)
                    END-IF
                 END-IF
              END-IF
           END-IF
           MOVE 0 TO SB-MATCH
           IF SB-AFTER-PRESENT = 1
              IF SB-AFTERLEN = 0
                 MOVE 1 TO SB-MATCH
              ELSE
                 MOVE SB-AFTER(1:1) TO SB-CH
                 MOVE FUNCTION ORD(SB-CH) TO SB-ORD
                 IF SB-ORD < 97 OR SB-ORD > 122
                    MOVE 1 TO SB-MATCH
                 END-IF
              END-IF
           END-IF
           EXIT.
