       IDENTIFICATION DIVISION.
       PROGRAM-ID. CHANGES.
      * Bounded file-change snapshots, Changed records, and undo for
      * lead delegate batches. Matches Rust change record shapes for
      * regular files and symlinks in non-Git writable directories.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 CH-MAX-FILES PIC S9(9) COMP-5 VALUE 512.
       01 CH-MAX-DIRBUF PIC S9(9) COMP-5 VALUE 65536.
       01 CH-MAX-STACK PIC S9(9) COMP-5 VALUE 64.
       01 CH-MAX-STORE PIC S9(9) COMP-5 VALUE 1048576.
       01 CH-DIRMODE PIC S9(9) COMP-5 VALUE 448.
       01 CH-FILEMODE PIC S9(9) COMP-5 VALUE 384.
       01 CH-ZERO PIC S9(9) COMP-5 VALUE 0.
       01 CH-EMPTY PIC X VALUE SPACE.
       01 CH-FAIL PIC S9(4) COMP-5.
       01 CH-RC PIC S9(9) COMP-5.
       01 CH-PTR PIC S9(9) COMP-5.
       01 CH-N PIC S9(9) COMP-5.
       01 CH-I PIC S9(9) COMP-5.
       01 CH-J PIC S9(9) COMP-5.
       01 CH-K PIC S9(9) COMP-5.
       01 CH-M PIC S9(9) COMP-5.
       01 CH-VAL PIC S9(18) COMP-5.
       01 CH-OK PIC S9(9) COMP-5.
       01 CH-ERR PIC X(512).
       01 CH-JERR PIC X(32).
       01 CH-JERRPOS PIC S9(9) COMP-5.
       01 CH-ROOT PIC S9(9) COMP-5.
       01 CH-NODE PIC S9(9) COMP-5.
       01 CH-CHILD PIC S9(9) COMP-5.
       01 CH-CHILD2 PIC S9(9) COMP-5.
       01 CH-ITEM PIC S9(9) COMP-5.
       01 CH-TYPE PIC S9(9) COMP-5.
       01 CH-CNT PIC S9(9) COMP-5.
       01 CH-KEY PIC X(256).
       01 CH-KEYLEN PIC S9(9) COMP-5.
       01 CH-STR PIC X(1048576).
       01 CH-STRLEN PIC S9(9) COMP-5.
       01 CH-ESC PIC X(1048576).
       01 CH-ESCLEN PIC S9(9) COMP-5.
       01 CH-ESCMAX PIC S9(9) COMP-5 VALUE 1048576.
       01 CH-ESC-SRC PIC X(4096).
       01 CH-ESC-SRCLEN PIC S9(9) COMP-5.
       01 CH-BUF PIC X(1048576).
       01 CH-BUFMAX PIC S9(9) COMP-5 VALUE 1048576.
       01 CH-BUFLEN PIC S9(9) COMP-5.
       01 CH-IS-PLAIN PIC S9(9) COMP-5.
       01 CH-DIRBUF PIC X(65536).
       01 CH-DIRBUFLEN PIC S9(9) COMP-5.
       01 CH-DIRCOUNT PIC S9(9) COMP-5.
       01 CH-DIROFF PIC S9(9) COMP-5.
       01 CH-ENTRY-TYPE PIC X.
       01 CH-NAME PIC X(1024).
       01 CH-NAMELEN PIC S9(9) COMP-5.
       01 CH-CURDIR PIC X(4096).
       01 CH-CURDIRLEN PIC S9(9) COMP-5.
       01 CH-PATH PIC X(4096).
       01 CH-PATHLEN PIC S9(9) COMP-5.
       01 CH-PATH2 PIC X(4096).
       01 CH-PATH2LEN PIC S9(9) COMP-5.
       01 CH-HIDDEN PIC S9(4) COMP-5.
       01 CH-WRITE-DIRS.
          05 CH-WD OCCURS 32.
             10 CH-WD-PATH PIC X(4096).
             10 CH-WD-LEN PIC S9(9) COMP-5.
       01 CH-WD-COUNT PIC S9(9) COMP-5.
       01 CH-STACK.
          05 CH-ST OCCURS 64.
             10 CH-ST-PATH PIC X(4096).
             10 CH-ST-LEN PIC S9(9) COMP-5.
       01 CH-ST-TOP PIC S9(9) COMP-5.
       01 CH-BEFORE-COUNT PIC S9(9) COMP-5.
       01 CH-BEFORE.
          05 CH-BF OCCURS 512.
             10 CH-BF-PATH PIC X(4096).
             10 CH-BF-LEN PIC S9(9) COMP-5.
             10 CH-BF-KIND PIC S9(4) COMP-5.
             10 CH-BF-SIZE PIC S9(18) COMP-5.
             10 CH-BF-MODE PIC S9(9) COMP-5.
             10 CH-BF-SHA PIC X(64).
             10 CH-BF-BLOB PIC S9(4) COMP-5.
       01 CH-AFTER-COUNT PIC S9(9) COMP-5.
       01 CH-AFTER.
          05 CH-AF OCCURS 512.
             10 CH-AF-PATH PIC X(4096).
             10 CH-AF-LEN PIC S9(9) COMP-5.
             10 CH-AF-KIND PIC S9(4) COMP-5.
             10 CH-AF-SIZE PIC S9(18) COMP-5.
             10 CH-AF-MODE PIC S9(9) COMP-5.
             10 CH-AF-SHA PIC X(64).
             10 CH-AF-BLOB PIC S9(4) COMP-5.
       01 CH-AF-MATCHED.
          05 CH-AFM PIC S9(4) COMP-5 OCCURS 512.
       01 CH-CHANGE-COUNT PIC S9(9) COMP-5.
       01 CH-CHANGES.
          05 CH-CH OCCURS 512.
             10 CH-CH-PATH PIC X(4096).
             10 CH-CH-LEN PIC S9(9) COMP-5.
             10 CH-CH-B-EXISTS PIC S9(4) COMP-5.
             10 CH-CH-B-KIND PIC S9(4) COMP-5.
             10 CH-CH-B-SIZE PIC S9(18) COMP-5.
             10 CH-CH-B-MODE PIC S9(9) COMP-5.
             10 CH-CH-B-SHA PIC X(64).
             10 CH-CH-B-BLOB PIC S9(4) COMP-5.
             10 CH-CH-A-EXISTS PIC S9(4) COMP-5.
             10 CH-CH-A-KIND PIC S9(4) COMP-5.
             10 CH-CH-A-SIZE PIC S9(18) COMP-5.
             10 CH-CH-A-MODE PIC S9(9) COMP-5.
             10 CH-CH-A-SHA PIC X(64).
             10 CH-CH-A-BLOB PIC S9(4) COMP-5.
       01 CH-TMP-CH.
          05 CH-TC-PATH PIC X(4096).
          05 CH-TC-LEN PIC S9(9) COMP-5.
          05 CH-TC-B-EXISTS PIC S9(4) COMP-5.
          05 CH-TC-B-KIND PIC S9(4) COMP-5.
          05 CH-TC-B-SIZE PIC S9(18) COMP-5.
          05 CH-TC-B-MODE PIC S9(9) COMP-5.
          05 CH-TC-B-SHA PIC X(64).
          05 CH-TC-B-BLOB PIC S9(4) COMP-5.
          05 CH-TC-A-EXISTS PIC S9(4) COMP-5.
          05 CH-TC-A-KIND PIC S9(4) COMP-5.
          05 CH-TC-A-SIZE PIC S9(18) COMP-5.
          05 CH-TC-A-MODE PIC S9(9) COMP-5.
          05 CH-TC-A-SHA PIC X(64).
          05 CH-TC-A-BLOB PIC S9(4) COMP-5.
       01 CH-SORT-I PIC S9(9) COMP-5.
       01 CH-SORT-J PIC S9(9) COMP-5.
       01 CH-BIDX PIC S9(9) COMP-5.
       01 CH-AIDX PIC S9(9) COMP-5.
       01 CH-HAS-BEFORE PIC S9(4) COMP-5.
       01 CH-HAS-AFTER PIC S9(4) COMP-5.
       01 CH-META-EXISTS PIC S9(9) COMP-5.
       01 CH-META-KIND PIC S9(9) COMP-5.
       01 CH-META-LEN PIC S9(18) COMP-5.
       01 CH-META-MODE PIC S9(9) COMP-5.
       01 CH-META-SHA PIC X(64).
       01 CH-MATCH-AFTER PIC S9(9) COMP-5.
       01 CH-DIFF-FOUND PIC S9(4) COMP-5.
       01 CH-BLOB-DIR PIC X(4096).
       01 CH-BLOB-DIRLEN PIC S9(9) COMP-5.
       01 CH-BLOB-PATH PIC X(4096).
       01 CH-BLOB-PATHLEN PIC S9(9) COMP-5.
       01 CH-BLOB-STORED PIC S9(4) COMP-5.
       01 CH-ANY-BLOB PIC S9(4) COMP-5.
       01 CH-SHA-OUT PIC X(64).
       01 CH-EXISTS PIC S9(9) COMP-5.
       01 CH-ID-IN PIC X(256).
       01 CH-IDLEN PIC S9(9) COMP-5.
       01 CH-JSON PIC X(4194304).
       01 CH-JSONLEN PIC S9(9) COMP-5.
       01 CH-JSONPTR PIC S9(9) COMP-5.
       01 CH-LIT PIC X(1024).
       01 CH-LITLEN PIC S9(9) COMP-5.
       01 CH-NUM-VAL PIC S9(18) COMP-5.
       01 CH-FMT-D PIC Z(17)9.
       01 CH-FMT-X PIC X(18).
       01 CH-FMT-X2 PIC X(18).
       01 CH-NUMLEN PIC S9(9) COMP-5.
       01 CH-TAILCODE PIC S9(4) COMP-5.
       01 CH-TAILOFF PIC S9(18) COMP-5.
       01 CH-TAILDET PIC X(512).
       01 CH-REC-COUNT PIC S9(9) COMP-5.
       01 CH-REC-I PIC S9(9) COMP-5.
       01 CH-REC-KIND PIC S9(4) COMP-5.
       01 CH-REC-PAYLOAD PIC X(4194304).
       01 CH-REC-PAYLOADLEN PIC S9(9) COMP-5.
       01 CH-REC-ERR PIC X(512).
       01 CH-SAY-START PIC S9(9) COMP-5.
       01 CH-SAY-ASKED PIC S9(9) COMP-5.
       01 CH-CUR-PUSHED PIC S9(4) COMP-5.
       01 CH-CUR-FORLEAD PIC S9(4) COMP-5.
       01 CH-FOR-LEAD PIC S9(4) COMP-5.
       01 CH-ANSWERED PIC S9(4) COMP-5.
       01 CH-UNDO-DOUBT PIC S9(4) COMP-5.
       01 CH-UNDO-DOUBT-RECORDED PIC S9(4) COMP-5.
       01 CH-UNDO-DOUBT-MSG PIC X(512).
       01 CH-CLOSE-END PIC S9(9) COMP-5.
       01 CH-WRITES-COUNT PIC S9(9) COMP-5.
       01 CH-WRITES-ROOTS.
          05 CH-WR OCCURS 32.
             10 CH-WR-PATH PIC X(4096).
             10 CH-WR-LEN PIC S9(9) COMP-5.
       01 CH-TST-TOP PIC S9(9) COMP-5.
       01 CH-TSTACK.
          05 CH-TST OCCURS 64.
             10 CH-TST-START PIC S9(9) COMP-5.
             10 CH-TST-ASKED PIC S9(9) COMP-5.
             10 CH-TST-END PIC S9(9) COMP-5.
             10 CH-TST-FORLEAD PIC S9(4) COMP-5.
       01 CH-VALID-FLAG PIC S9(4) COMP-5.
       01 CH-HEX-I PIC S9(9) COMP-5.
       01 CH-HEX-CH PIC X.
       01 CH-SAY-NEW PIC S9(4) COMP-5.
       01 CH-SAY-NOTE PIC S9(4) COMP-5.
       01 CH-SAY-FORLEAD PIC S9(4) COMP-5.
       01 CH-UP-I PIC S9(9) COMP-5.
       01 CH-UP-J PIC S9(9) COMP-5.
       01 CH-UP-K PIC S9(9) COMP-5.
       01 CH-PATH-ROOT-FOUND PIC S9(4) COMP-5.
       01 CH-GIT-PREFIX PIC X(4096).
       01 CH-GIT-PREFIXLEN PIC S9(9) COMP-5.
       01 CH-GIT-TEST PIC X(4096).
       01 CH-GIT-TESTLEN PIC S9(9) COMP-5.
       01 CH-GIT-EXISTS PIC S9(9) COMP-5.
       01 CH-GIT-SLASH PIC S9(9) COMP-5.
       01 CH-CH-VAL PIC S9(18) COMP-5.
       01 CH-CH-OK PIC S9(9) COMP-5.
       01 CH-TARGET-START PIC S9(9) COMP-5.
       01 CH-TARGET-ASKED PIC S9(9) COMP-5.
       01 CH-TARGET-END PIC S9(9) COMP-5.
       01 CH-TARGET-FOUND PIC S9(4) COMP-5.
       01 CH-TEXT PIC X(1048576).
       01 CH-TEXTLEN PIC S9(9) COMP-5.
       01 CH-ASKED PIC X(4096).
       01 CH-ASKEDLEN PIC S9(9) COMP-5.
       01 CH-FW-I PIC S9(9) COMP-5.
       01 CH-FW-START PIC S9(9) COMP-5.
       01 CH-FW-WLEN PIC S9(9) COMP-5.
       01 CH-FW-ORD PIC S9(9) COMP-5.
       01 CH-FW-CH PIC X.
       01 CH-COMMAND-COUNT PIC S9(9) COMP-5.
       01 CH-COMMANDS.
          05 CH-CMD OCCURS 64.
             10 CH-CMD-ID PIC X(256).
             10 CH-CMD-IDLEN PIC S9(9) COMP-5.
       01 CH-MATCH-BEFORE PIC S9(4) COMP-5.
       01 CH-MATCH-AFTER-FLAG PIC S9(4) COMP-5.
       01 CH-NEED-RESTORE.
          05 CH-NR PIC S9(4) COMP-5 OCCURS 512.
       01 CH-NEED-DELETE.
          05 CH-ND PIC S9(4) COMP-5 OCCURS 512.
       01 CH-ALREADY-BACK.
          05 CH-AB PIC S9(4) COMP-5 OCCURS 512.
       01 CH-UB-EXISTS PIC S9(4) COMP-5.
       01 CH-UB-LEN PIC S9(18) COMP-5.
       01 CH-UB-MODE PIC S9(9) COMP-5.
       01 CH-UB-SHA PIC X(64).
       01 CH-UB-BLOB PIC S9(4) COMP-5.
       01 CH-UA-EXISTS PIC S9(4) COMP-5.
       01 CH-UA-LEN PIC S9(18) COMP-5.
       01 CH-UA-MODE PIC S9(9) COMP-5.
       01 CH-UA-SHA PIC X(64).
       01 CH-UA-BLOB PIC S9(4) COMP-5.
       01 CH-SAVED-BLOB PIC S9(4) COMP-5.
       01 CH-SAVED-SIZE PIC S9(18) COMP-5.
       01 CH-SAVED-MODE PIC S9(9) COMP-5.
       01 CH-SAVED-SHA PIC X(64).
       01 CH-UNDO-PREFIX PIC X(32).
       01 CH-UNDO-PREFIXLEN PIC S9(9) COMP-5.
       01 CH-UNDO-ANY PIC S9(4) COMP-5.
       01 CH-RESULT-PTR PIC S9(9) COMP-5.
       01 CH-SKIP-FILE PIC S9(4) COMP-5.
       01 CH-TMP-EXISTS PIC S9(9) COMP-5.
       01 CH-TMP-KIND PIC S9(9) COMP-5.
       01 CH-TMP-LEN PIC S9(18) COMP-5.
       01 CH-TMP-MODE PIC S9(9) COMP-5.
       01 CH-TMP-SHA PIC X(64).
       01 CH-TMP-BUF-LEN PIC S9(9) COMP-5.
       01 CH-UNDO-MSG PIC X(512).
       LINKAGE SECTION.
       01 L-THREAD PIC X(4096).
       01 L-THREADLEN PIC S9(9) COMP-5.
       01 L-VIEW PIC X(4194304).
       01 L-VIEWLEN PIC S9(9) COMP-5.
       01 L-ID PIC X(256).
       01 L-IDLEN PIC S9(9) COMP-5.
       01 L-RESULT PIC X(1048576).
       01 L-RESULTMAX PIC S9(9) COMP-5.
       01 L-RESULTLEN PIC S9(9) COMP-5.
       01 L-ERR PIC X(512).
       PROCEDURE DIVISION.
       ENTRY "CHANGES-SNAPSHOT" USING
             L-THREAD L-THREADLEN L-VIEW L-VIEWLEN L-ERR.
           MOVE SPACES TO L-ERR CH-ERR
           MOVE 0 TO CH-FAIL
           PERFORM CH-SNAPSHOT
           IF CH-FAIL = 1
              MOVE CH-ERR TO L-ERR
           END-IF
           GOBACK.

       ENTRY "CHANGES-RECORD" USING
             L-THREAD L-THREADLEN L-VIEW L-VIEWLEN
             L-ID L-IDLEN L-ERR.
           MOVE SPACES TO L-ERR CH-ERR
           MOVE 0 TO CH-FAIL
           MOVE SPACES TO CH-ID-IN
           MOVE L-IDLEN TO CH-IDLEN
           IF L-IDLEN > 0
              MOVE L-ID(1:L-IDLEN) TO CH-ID-IN(1:L-IDLEN)
           END-IF
           PERFORM CH-RECORD
           IF CH-FAIL = 1
              MOVE CH-ERR TO L-ERR
           END-IF
           GOBACK.

       ENTRY "CHANGES-UNDO" USING
             L-THREAD L-THREADLEN
             L-RESULT L-RESULTMAX L-RESULTLEN L-ERR.
           MOVE SPACES TO L-ERR CH-ERR L-RESULT
           MOVE 0 TO L-RESULTLEN CH-FAIL
           MOVE 1 TO CH-RESULT-PTR
           PERFORM CH-UNDO
           IF CH-FAIL = 1
              MOVE CH-ERR TO L-ERR
           ELSE
              COMPUTE L-RESULTLEN = CH-RESULT-PTR - 1
           END-IF
           GOBACK.

       CH-SNAPSHOT.
           MOVE 0 TO CH-BEFORE-COUNT CH-ANY-BLOB
           PERFORM CH-COLLECT
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CH-AFTER-COUNT TO CH-BEFORE-COUNT
           PERFORM VARYING CH-I FROM 1 BY 1
              UNTIL CH-I > CH-AFTER-COUNT OR CH-FAIL = 1
              MOVE CH-AF-PATH(CH-I) TO CH-BF-PATH(CH-I)
              MOVE CH-AF-LEN(CH-I) TO CH-BF-LEN(CH-I)
              MOVE CH-AF-KIND(CH-I) TO CH-BF-KIND(CH-I)
              MOVE CH-AF-SIZE(CH-I) TO CH-BF-SIZE(CH-I)
              MOVE CH-AF-MODE(CH-I) TO CH-BF-MODE(CH-I)
              MOVE CH-AF-SHA(CH-I) TO CH-BF-SHA(CH-I)
              MOVE 0 TO CH-BF-BLOB(CH-I)
              PERFORM CH-STORE-BF-BLOB
           END-PERFORM
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF CH-ANY-BLOB = 1
              PERFORM CH-SYNC-BLOBS
           END-IF
           EXIT.

       CH-RECORD.
           MOVE 0 TO CH-CHANGE-COUNT CH-ANY-BLOB
           PERFORM CH-COLLECT
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM CH-BUILD-CHANGES
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF CH-ANY-BLOB = 1
              PERFORM CH-SYNC-BLOBS
              IF CH-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
           END-IF
           IF CH-CHANGE-COUNT = 0
              EXIT PARAGRAPH
           END-IF
           PERFORM CH-SORT-CHANGES
           PERFORM CH-BUILD-CHANGED-JSON
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO CH-SHA-OUT CH-ERR
           CALL "JOURNAL-APPEND" USING L-THREAD L-THREADLEN
             CH-JSON CH-JSONLEN CH-SHA-OUT CH-ERR
           IF CH-ERR NOT = SPACES
              MOVE 1 TO CH-FAIL
              MOVE CH-ERR TO CH-ERR
           END-IF
           EXIT.

       CH-PARSE-VIEW.
           MOVE 0 TO CH-WD-COUNT
           IF L-VIEWLEN <= 0
              EXIT PARAGRAPH
           END-IF
           IF L-VIEWLEN = 4
              IF L-VIEW(1:4) = "null"
                 EXIT PARAGRAPH
              END-IF
           END-IF
           MOVE SPACES TO CH-JERR
           CALL "JSON-PARSE" USING L-VIEW L-VIEWLEN CH-ROOT
             CH-JERR CH-JERRPOS
           IF CH-ROOT = 0
              MOVE 1 TO CH-FAIL
              MOVE "invalid view JSON" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE CH-ROOT TO CH-NODE
           MOVE "write" TO CH-KEY
           MOVE 5 TO CH-KEYLEN
           CALL "JSON-FIND" USING CH-NODE CH-KEY CH-KEYLEN CH-CHILD
           IF CH-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING CH-CHILD CH-TYPE
           IF CH-TYPE NOT = 2
              MOVE 1 TO CH-FAIL
              MOVE "invalid view write array" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-ARRAY-COUNT" USING CH-CHILD CH-CNT
           IF CH-CNT > 32
              MOVE 1 TO CH-FAIL
              MOVE "resource_limit: too many write directories"
                TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE CH-CHILD TO CH-CHILD2
           PERFORM VARYING CH-I FROM 1 BY 1 UNTIL CH-I > CH-CNT
              CALL "JSON-ARRAY-AT" USING CH-CHILD2 CH-I CH-ITEM
              MOVE SPACES TO CH-JERR
              MOVE 0 TO CH-STRLEN
              CALL "JSON-GET-STRING" USING CH-ITEM CH-STR
                1048576 CH-STRLEN CH-JERR
              IF CH-JERR NOT = SPACES OR CH-STRLEN > 4096
                 MOVE 1 TO CH-FAIL
                 MOVE "invalid view write path" TO CH-ERR
                 EXIT PARAGRAPH
              END-IF
              IF CH-STRLEN < 1 OR CH-STR(1:1) NOT = "/"
                 MOVE 1 TO CH-FAIL
                 MOVE "invalid writable directory path" TO CH-ERR
                 EXIT PARAGRAPH
              END-IF
              PERFORM CH-NORMALIZE-WRITE-PATH
              IF CH-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
              MOVE 0 TO CH-VALID-FLAG
              PERFORM VARYING CH-J FROM 1 BY 1
                 UNTIL CH-J > CH-WD-COUNT OR CH-VALID-FLAG = 1
                 IF CH-WD-LEN(CH-J) = CH-STRLEN AND
                    CH-WD-PATH(CH-J)(1:CH-STRLEN) =
                    CH-STR(1:CH-STRLEN)
                    MOVE 1 TO CH-VALID-FLAG
                 END-IF
              END-PERFORM
              IF CH-VALID-FLAG = 0
                 ADD 1 TO CH-WD-COUNT
                 MOVE CH-STRLEN TO CH-WD-LEN(CH-WD-COUNT)
                 IF CH-STRLEN > 0
                    MOVE CH-STR(1:CH-STRLEN)
                      TO CH-WD-PATH(CH-WD-COUNT)(1:CH-STRLEN)
                 END-IF
              END-IF
           END-PERFORM
           EXIT.

       CH-NORMALIZE-WRITE-PATH.
           PERFORM UNTIL CH-STRLEN <= 1
              IF CH-STR(CH-STRLEN:1) = "/"
                 SUBTRACT 1 FROM CH-STRLEN
              ELSE
                 EXIT PERFORM
              END-IF
           END-PERFORM
           EXIT.

       CH-COLLECT.
           MOVE 0 TO CH-AFTER-COUNT CH-ST-TOP
           PERFORM CH-PARSE-VIEW
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING CH-I FROM 1 BY 1
              UNTIL CH-I > CH-WD-COUNT OR CH-FAIL = 1
              MOVE CH-WD-LEN(CH-I) TO CH-GIT-PREFIXLEN
              MOVE SPACES TO CH-GIT-PREFIX
              IF CH-WD-LEN(CH-I) > 0
                 MOVE CH-WD-PATH(CH-I)(1:CH-WD-LEN(CH-I))
                   TO CH-GIT-PREFIX(1:CH-WD-LEN(CH-I))
              END-IF
              PERFORM CH-CHECK-GIT-ANCESTORS
              IF CH-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
              MOVE CH-WD-LEN(CH-I) TO CH-ST-LEN(1)
              MOVE SPACES TO CH-ST-PATH(1)
              IF CH-WD-LEN(CH-I) > 0
                 MOVE CH-WD-PATH(CH-I)(1:CH-WD-LEN(CH-I))
                   TO CH-ST-PATH(1)(1:CH-WD-LEN(CH-I))
              END-IF
              MOVE 1 TO CH-ST-TOP
              PERFORM UNTIL CH-ST-TOP = 0 OR CH-FAIL = 1
                 MOVE CH-ST-LEN(CH-ST-TOP) TO CH-CURDIRLEN
                 MOVE SPACES TO CH-CURDIR
                 IF CH-CURDIRLEN > 0
                    MOVE CH-ST-PATH(CH-ST-TOP)(1:CH-CURDIRLEN)
                      TO CH-CURDIR(1:CH-CURDIRLEN)
                 END-IF
                 SUBTRACT 1 FROM CH-ST-TOP
                 MOVE 0 TO CH-DIRBUFLEN CH-DIRCOUNT
                 CALL "sp_list_dir" USING CH-CURDIR CH-CURDIRLEN
                   CH-DIRBUF CH-MAX-DIRBUF CH-DIRBUFLEN CH-DIRCOUNT
                   RETURNING CH-RC
                 IF CH-RC NOT = 0
                    MOVE 1 TO CH-FAIL
                    MOVE "cannot list writable directory" TO CH-ERR
                    EXIT PARAGRAPH
                 END-IF
                 PERFORM CH-WALK-ENTRIES
              END-PERFORM
           END-PERFORM
           EXIT.

       CH-CHECK-GIT-ANCESTORS.
           PERFORM UNTIL CH-GIT-PREFIXLEN = 0
              IF CH-GIT-PREFIXLEN + 6 > 4096
                 MOVE 1 TO CH-FAIL
                 MOVE "resource_limit: change path too long" TO CH-ERR
                 EXIT PARAGRAPH
              END-IF
              MOVE SPACES TO CH-GIT-TEST
              MOVE CH-GIT-PREFIX(1:CH-GIT-PREFIXLEN)
                TO CH-GIT-TEST(1:CH-GIT-PREFIXLEN)
              MOVE "/.git" TO CH-GIT-TEST(CH-GIT-PREFIXLEN + 1:5)
              COMPUTE CH-GIT-TESTLEN = CH-GIT-PREFIXLEN + 5
              CALL "sp_lstat_exists" USING CH-GIT-TEST CH-GIT-TESTLEN
                CH-GIT-EXISTS RETURNING CH-RC
              IF CH-RC NOT = 0
                 MOVE 1 TO CH-FAIL
                 MOVE "cannot inspect writable directory" TO CH-ERR
                 EXIT PARAGRAPH
              END-IF
              IF CH-GIT-EXISTS = 1
                 MOVE 1 TO CH-FAIL
                 MOVE "not_ported: git repository change tracking"
                   TO CH-ERR
                 EXIT PARAGRAPH
              END-IF
              IF CH-GIT-PREFIXLEN = 1
                 MOVE 0 TO CH-GIT-PREFIXLEN
              ELSE
                 MOVE 0 TO CH-GIT-SLASH
                 PERFORM VARYING CH-K FROM CH-GIT-PREFIXLEN BY -1
                    UNTIL CH-K < 1 OR CH-GIT-SLASH > 0
                    IF CH-GIT-PREFIX(CH-K:1) = "/"
                       MOVE CH-K TO CH-GIT-SLASH
                    END-IF
                 END-PERFORM
                 IF CH-GIT-SLASH <= 1
                    MOVE 1 TO CH-GIT-PREFIXLEN
                 ELSE
                    COMPUTE CH-GIT-PREFIXLEN = CH-GIT-SLASH - 1
                 END-IF
              END-IF
           END-PERFORM
           EXIT.

       CH-WALK-ENTRIES.
           MOVE 1 TO CH-DIROFF
           PERFORM UNTIL CH-DIROFF > CH-DIRBUFLEN OR CH-FAIL = 1
              MOVE CH-DIRBUF(CH-DIROFF:1) TO CH-ENTRY-TYPE
              ADD 1 TO CH-DIROFF
              MOVE 0 TO CH-NAMELEN
              MOVE SPACES TO CH-NAME
              PERFORM UNTIL CH-DIROFF > CH-DIRBUFLEN OR
                 CH-DIRBUF(CH-DIROFF:1) = X"00"
                 IF CH-NAMELEN < 1024
                    ADD 1 TO CH-NAMELEN
                    MOVE CH-DIRBUF(CH-DIROFF:1)
                      TO CH-NAME(CH-NAMELEN:1)
                 END-IF
                 ADD 1 TO CH-DIROFF
              END-PERFORM
              IF CH-DIROFF <= CH-DIRBUFLEN
                 ADD 1 TO CH-DIROFF
              END-IF
              PERFORM CH-ENTRY-PATH
              IF CH-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
              IF CH-NAMELEN = 4
                 IF FUNCTION LOWER-CASE(CH-NAME(1:4)) = ".git"
                    MOVE 1 TO CH-FAIL
                    MOVE "not_ported: git repository change tracking"
                      TO CH-ERR
                    EXIT PARAGRAPH
                 END-IF
              END-IF
              CALL "SANDBOX-PATH-HIDDEN" USING CH-PATH2
                CH-PATH2LEN CH-HIDDEN
              IF CH-HIDDEN = 0
                 EVALUATE CH-ENTRY-TYPE
                    WHEN "D"
                       PERFORM CH-PUSH-DIR
                    WHEN "F"
                       PERFORM CH-ADD-FILE
                    WHEN "L"
                       PERFORM CH-ADD-FILE
                 END-EVALUATE
              END-IF
           END-PERFORM
           EXIT.

       CH-ENTRY-PATH.
           IF CH-CURDIRLEN + CH-NAMELEN + 2 > 4096
              MOVE 1 TO CH-FAIL
              MOVE "resource_limit: change path too long" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO CH-PATH2
           MOVE CH-CURDIR(1:CH-CURDIRLEN)
             TO CH-PATH2(1:CH-CURDIRLEN)
           MOVE "/" TO CH-PATH2(CH-CURDIRLEN + 1:1)
           IF CH-NAMELEN > 0
              MOVE CH-NAME(1:CH-NAMELEN)
                TO CH-PATH2(CH-CURDIRLEN + 2:CH-NAMELEN)
           END-IF
           COMPUTE CH-PATH2LEN = CH-CURDIRLEN + 1 + CH-NAMELEN
           EXIT.

       CH-PUSH-DIR.
           IF CH-ST-TOP >= CH-MAX-STACK
              MOVE 1 TO CH-FAIL
              MOVE "resource_limit: change directory depth" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           ADD 1 TO CH-ST-TOP
           MOVE CH-PATH2LEN TO CH-ST-LEN(CH-ST-TOP)
           MOVE SPACES TO CH-ST-PATH(CH-ST-TOP)
           IF CH-PATH2LEN > 0
              MOVE CH-PATH2(1:CH-PATH2LEN)
                TO CH-ST-PATH(CH-ST-TOP)(1:CH-PATH2LEN)
           END-IF
           EXIT.

       CH-ADD-FILE.
           IF CH-AFTER-COUNT >= CH-MAX-FILES
              MOVE 1 TO CH-FAIL
              MOVE "resource_limit: too many changed files" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO CH-VALID-FLAG
           PERFORM VARYING CH-J FROM 1 BY 1
              UNTIL CH-J > CH-AFTER-COUNT OR CH-VALID-FLAG = 1
              IF CH-AF-LEN(CH-J) = CH-PATH2LEN AND
                 CH-AF-PATH(CH-J)(1:CH-PATH2LEN) =
                 CH-PATH2(1:CH-PATH2LEN)
                 MOVE 1 TO CH-VALID-FLAG
              END-IF
           END-PERFORM
           IF CH-VALID-FLAG = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CH-PATH2LEN TO CH-PATHLEN
           MOVE SPACES TO CH-PATH
           IF CH-PATH2LEN > 0
              MOVE CH-PATH2(1:CH-PATH2LEN) TO CH-PATH(1:CH-PATH2LEN)
           END-IF
           PERFORM CH-META-FILE
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF CH-META-EXISTS = 0
              EXIT PARAGRAPH
           END-IF
           IF CH-META-KIND NOT = 1 AND CH-META-KIND NOT = 3
              EXIT PARAGRAPH
           END-IF
           ADD 1 TO CH-AFTER-COUNT
           MOVE CH-PATHLEN TO CH-AF-LEN(CH-AFTER-COUNT)
           MOVE SPACES TO CH-AF-PATH(CH-AFTER-COUNT)
           IF CH-PATHLEN > 0
              MOVE CH-PATH(1:CH-PATHLEN)
                TO CH-AF-PATH(CH-AFTER-COUNT)(1:CH-PATHLEN)
           END-IF
           MOVE CH-META-KIND TO CH-AF-KIND(CH-AFTER-COUNT)
           MOVE CH-META-LEN TO CH-AF-SIZE(CH-AFTER-COUNT)
           MOVE CH-META-MODE TO CH-AF-MODE(CH-AFTER-COUNT)
           MOVE CH-META-SHA TO CH-AF-SHA(CH-AFTER-COUNT)
           MOVE 0 TO CH-AF-BLOB(CH-AFTER-COUNT)
           EXIT.

       CH-META-FILE.
           MOVE 0 TO CH-META-EXISTS CH-META-KIND CH-META-LEN
           MOVE 0 TO CH-META-MODE
           MOVE SPACES TO CH-META-SHA
           CALL "sp_stat_meta" USING CH-PATH CH-PATHLEN
             CH-META-EXISTS CH-META-KIND CH-META-LEN CH-META-MODE
             RETURNING CH-RC
           IF CH-RC NOT = 0
              MOVE 1 TO CH-FAIL
              MOVE "cannot inspect file metadata" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           IF CH-META-EXISTS = 0
              EXIT PARAGRAPH
           END-IF
           IF CH-META-KIND = 1
              CALL "sp_sha256_file" USING CH-PATH CH-PATHLEN
                CH-META-SHA RETURNING CH-RC
              IF CH-RC NOT = 0
                 MOVE 1 TO CH-FAIL
                 MOVE "cannot hash file contents" TO CH-ERR
                 EXIT PARAGRAPH
              END-IF
           ELSE
              IF CH-META-KIND = 3
                 MOVE CH-BUFMAX TO CH-BUFLEN
                 CALL "sp_read_symlink" USING CH-PATH CH-PATHLEN
                   CH-BUF CH-BUFMAX CH-BUFLEN RETURNING CH-RC
                 IF CH-RC NOT = 0 OR CH-BUFLEN > CH-BUFMAX
                    MOVE 1 TO CH-FAIL
                    MOVE "cannot read symbolic link" TO CH-ERR
                    EXIT PARAGRAPH
                 END-IF
                 MOVE CH-BUFLEN TO CH-META-LEN
                 CALL "sp_sha256" USING CH-EMPTY CH-ZERO
                   CH-BUF CH-BUFLEN CH-META-SHA
              END-IF
           END-IF
           EXIT.

       CH-STORE-BF-BLOB.
           MOVE 0 TO CH-BF-BLOB(CH-I)
           IF CH-BF-SIZE(CH-I) > CH-MAX-STORE
              EXIT PARAGRAPH
           END-IF
           MOVE CH-BF-LEN(CH-I) TO CH-PATHLEN
           MOVE SPACES TO CH-PATH
           IF CH-PATHLEN > 0
              MOVE CH-BF-PATH(CH-I)(1:CH-PATHLEN)
                TO CH-PATH(1:CH-PATHLEN)
           END-IF
           MOVE CH-BF-KIND(CH-I) TO CH-META-KIND
           MOVE CH-BF-SIZE(CH-I) TO CH-META-LEN
           MOVE CH-BF-SHA(CH-I) TO CH-META-SHA
           PERFORM CH-STORE-BLOB
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF CH-BLOB-STORED = 1
              MOVE 1 TO CH-BF-BLOB(CH-I)
              MOVE 1 TO CH-ANY-BLOB
           END-IF
           EXIT.

       CH-STORE-AF-BLOB.
           MOVE 0 TO CH-AF-BLOB(CH-AIDX)
           IF CH-AF-SIZE(CH-AIDX) > CH-MAX-STORE
              EXIT PARAGRAPH
           END-IF
           MOVE CH-AF-LEN(CH-AIDX) TO CH-PATHLEN
           MOVE SPACES TO CH-PATH
           IF CH-PATHLEN > 0
              MOVE CH-AF-PATH(CH-AIDX)(1:CH-PATHLEN)
                TO CH-PATH(1:CH-PATHLEN)
           END-IF
           MOVE CH-AF-KIND(CH-AIDX) TO CH-META-KIND
           MOVE CH-AF-SIZE(CH-AIDX) TO CH-META-LEN
           MOVE CH-AF-SHA(CH-AIDX) TO CH-META-SHA
           PERFORM CH-STORE-BLOB
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF CH-BLOB-STORED = 1
              MOVE 1 TO CH-AF-BLOB(CH-AIDX)
              MOVE 1 TO CH-ANY-BLOB
           END-IF
           EXIT.

       CH-STORE-BLOB.
           MOVE 0 TO CH-BLOB-STORED
           MOVE 0 TO CH-BUFLEN
           IF CH-META-KIND = 3
              MOVE CH-BUFMAX TO CH-BUFLEN
              CALL "sp_read_symlink" USING CH-PATH CH-PATHLEN
                CH-BUF CH-BUFMAX CH-BUFLEN RETURNING CH-RC
              IF CH-RC NOT = 0 OR CH-BUFLEN > CH-BUFMAX
                 MOVE 1 TO CH-FAIL
                 MOVE "cannot read symbolic link content" TO CH-ERR
                 EXIT PARAGRAPH
              END-IF
           ELSE
              MOVE CH-BUFMAX TO CH-BUFLEN
              CALL "sp_read_plain_file" USING CH-PATH CH-PATHLEN
                CH-BUF CH-BUFMAX CH-BUFLEN CH-IS-PLAIN
                RETURNING CH-RC
              IF CH-RC NOT = 0 OR CH-IS-PLAIN NOT = 1
                 MOVE 1 TO CH-FAIL
                 MOVE "cannot read file content" TO CH-ERR
                 EXIT PARAGRAPH
              END-IF
           END-IF
           IF CH-BUFLEN NOT = CH-META-LEN
              MOVE 1 TO CH-FAIL
              MOVE "file changed while recording changes" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           CALL "sp_sha256" USING CH-EMPTY CH-ZERO CH-BUF
             CH-BUFLEN CH-SHA-OUT
           IF CH-SHA-OUT NOT = CH-META-SHA
              MOVE 1 TO CH-FAIL
              MOVE "file changed while recording changes" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           PERFORM CH-BLOB-PATHS
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO CH-EXISTS
           CALL "sp_file_exists" USING CH-BLOB-PATH CH-BLOB-PATHLEN
             CH-EXISTS RETURNING CH-RC
           IF CH-RC NOT = 0
              MOVE 1 TO CH-FAIL
              MOVE "cannot check content blob" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           IF CH-EXISTS = 1
              PERFORM CH-VERIFY-BLOB
              IF CH-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
              MOVE 1 TO CH-BLOB-STORED
              EXIT PARAGRAPH
           END-IF
           CALL "sp_write_file_new" USING CH-BLOB-PATH CH-BLOB-PATHLEN
             CH-BUF CH-BUFLEN CH-FILEMODE RETURNING CH-RC
           IF CH-RC = 17
              PERFORM CH-VERIFY-BLOB
              IF CH-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
              MOVE 1 TO CH-BLOB-STORED
              EXIT PARAGRAPH
           END-IF
           IF CH-RC NOT = 0
              MOVE 1 TO CH-FAIL
              MOVE "cannot write content blob" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO CH-BLOB-STORED
           EXIT.

       CH-BLOB-PATHS.
           MOVE CH-META-SHA TO CH-TMP-SHA
           PERFORM CH-VALIDATE-HEX64
           IF CH-VALID-FLAG NOT = 1
              MOVE 1 TO CH-FAIL
              MOVE "invalid blob identifier" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           IF L-THREADLEN + 7 > 4096
              MOVE 1 TO CH-FAIL
              MOVE "resource_limit: blob path too long" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO CH-BLOB-DIR
           MOVE L-THREAD(1:L-THREADLEN) TO CH-BLOB-DIR(1:L-THREADLEN)
           MOVE "/blobs" TO CH-BLOB-DIR(L-THREADLEN + 1:6)
           COMPUTE CH-BLOB-DIRLEN = L-THREADLEN + 6
           CALL "sp_mkdir" USING CH-BLOB-DIR CH-BLOB-DIRLEN CH-DIRMODE
             RETURNING CH-RC
           IF CH-RC NOT = 0 AND CH-RC NOT = 17
              MOVE 1 TO CH-FAIL
              MOVE "cannot create blobs directory" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           IF CH-BLOB-DIRLEN + 66 > 4096
              MOVE 1 TO CH-FAIL
              MOVE "resource_limit: blob path too long" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO CH-BLOB-PATH
           MOVE CH-BLOB-DIR(1:CH-BLOB-DIRLEN)
             TO CH-BLOB-PATH(1:CH-BLOB-DIRLEN)
           MOVE "/" TO CH-BLOB-PATH(CH-BLOB-DIRLEN + 1:1)
           MOVE CH-META-SHA(1:64)
             TO CH-BLOB-PATH(CH-BLOB-DIRLEN + 2:64)
           COMPUTE CH-BLOB-PATHLEN = CH-BLOB-DIRLEN + 65
           EXIT.

       CH-VERIFY-BLOB.
           MOVE CH-BUFMAX TO CH-BUFLEN
           CALL "sp_read_plain_file" USING CH-BLOB-PATH
             CH-BLOB-PATHLEN CH-BUF CH-BUFMAX CH-BUFLEN CH-IS-PLAIN
             RETURNING CH-RC
           IF CH-RC NOT = 0 OR CH-IS-PLAIN NOT = 1
              MOVE 1 TO CH-FAIL
              MOVE "cannot read existing content blob" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           IF CH-BUFLEN NOT = CH-META-LEN
              MOVE 1 TO CH-FAIL
              MOVE "existing content blob has wrong length" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           CALL "sp_sha256" USING CH-EMPTY CH-ZERO CH-BUF
             CH-BUFLEN CH-SHA-OUT
           IF CH-SHA-OUT NOT = CH-META-SHA
              MOVE 1 TO CH-FAIL
              MOVE "existing content blob has wrong hash" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           EXIT.

       CH-SYNC-BLOBS.
           IF L-THREADLEN + 6 > 4096
              MOVE 1 TO CH-FAIL
              MOVE "resource_limit: blob path too long" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO CH-BLOB-DIR
           MOVE L-THREAD(1:L-THREADLEN) TO CH-BLOB-DIR(1:L-THREADLEN)
           MOVE "/blobs" TO CH-BLOB-DIR(L-THREADLEN + 1:6)
           COMPUTE CH-BLOB-DIRLEN = L-THREADLEN + 6
           CALL "sp_sync_dir" USING CH-BLOB-DIR CH-BLOB-DIRLEN
             RETURNING CH-RC
           IF CH-RC NOT = 0
              MOVE 1 TO CH-FAIL
              MOVE "cannot sync content blobs" TO CH-ERR
           END-IF
           EXIT.

       CH-BUILD-CHANGES.
           MOVE 0 TO CH-CHANGE-COUNT
           PERFORM VARYING CH-I FROM 1 BY 1
              UNTIL CH-I > 512
              MOVE 0 TO CH-AFM(CH-I)
           END-PERFORM
           PERFORM VARYING CH-I FROM 1 BY 1
              UNTIL CH-I > CH-BEFORE-COUNT OR CH-FAIL = 1
              MOVE 0 TO CH-DIFF-FOUND CH-MATCH-AFTER
              PERFORM VARYING CH-J FROM 1 BY 1
                 UNTIL CH-J > CH-AFTER-COUNT OR CH-DIFF-FOUND = 1
                 IF CH-BF-PATH(CH-I)(1:CH-BF-LEN(CH-I)) =
                    CH-AF-PATH(CH-J)(1:CH-AF-LEN(CH-J))
                    MOVE 1 TO CH-DIFF-FOUND
                    MOVE CH-J TO CH-MATCH-AFTER
                    MOVE 1 TO CH-AFM(CH-J)
                 END-IF
              END-PERFORM
              IF CH-DIFF-FOUND = 0
                 MOVE CH-I TO CH-BIDX
                 MOVE 1 TO CH-HAS-BEFORE
                 MOVE 0 TO CH-HAS-AFTER
                 PERFORM CH-ADD-CHANGE
              ELSE
                 IF CH-BF-SIZE(CH-I) NOT = CH-AF-SIZE(CH-MATCH-AFTER)
                    OR CH-BF-MODE(CH-I) NOT =
                       CH-AF-MODE(CH-MATCH-AFTER)
                    OR CH-BF-SHA(CH-I) NOT =
                       CH-AF-SHA(CH-MATCH-AFTER)
                    OR CH-BF-KIND(CH-I) NOT =
                       CH-AF-KIND(CH-MATCH-AFTER)
                    MOVE CH-I TO CH-BIDX
                    MOVE CH-MATCH-AFTER TO CH-AIDX
                    MOVE 1 TO CH-HAS-BEFORE CH-HAS-AFTER
                    PERFORM CH-STORE-AF-BLOB
                    IF CH-FAIL = 1
                       EXIT PARAGRAPH
                    END-IF
                    PERFORM CH-ADD-CHANGE
                 END-IF
              END-IF
           END-PERFORM
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING CH-J FROM 1 BY 1
              UNTIL CH-J > CH-AFTER-COUNT OR CH-FAIL = 1
              IF CH-AFM(CH-J) = 0
                 MOVE CH-J TO CH-AIDX
                 MOVE 0 TO CH-HAS-BEFORE
                 MOVE 1 TO CH-HAS-AFTER
                 PERFORM CH-STORE-AF-BLOB
                 IF CH-FAIL = 1
                    EXIT PARAGRAPH
                 END-IF
                 PERFORM CH-ADD-CHANGE
              END-IF
           END-PERFORM
           EXIT.

       CH-ADD-CHANGE.
           IF CH-CHANGE-COUNT >= CH-MAX-FILES
              MOVE 1 TO CH-FAIL
              MOVE "resource_limit: too many changed files" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           ADD 1 TO CH-CHANGE-COUNT
           MOVE 0 TO CH-CH-B-EXISTS(CH-CHANGE-COUNT)
           MOVE 0 TO CH-CH-A-EXISTS(CH-CHANGE-COUNT)
           MOVE 0 TO CH-CH-B-BLOB(CH-CHANGE-COUNT)
           MOVE 0 TO CH-CH-A-BLOB(CH-CHANGE-COUNT)
           MOVE SPACES TO CH-CH-PATH(CH-CHANGE-COUNT)
           IF CH-HAS-BEFORE = 1
              MOVE 1 TO CH-CH-B-EXISTS(CH-CHANGE-COUNT)
              MOVE CH-BF-LEN(CH-BIDX) TO CH-CH-LEN(CH-CHANGE-COUNT)
              IF CH-CH-LEN(CH-CHANGE-COUNT) > 0
                 MOVE CH-BF-PATH(CH-BIDX)
                   (1:CH-CH-LEN(CH-CHANGE-COUNT))
                   TO CH-CH-PATH(CH-CHANGE-COUNT)
                     (1:CH-CH-LEN(CH-CHANGE-COUNT))
              END-IF
              MOVE CH-BF-KIND(CH-BIDX)
                TO CH-CH-B-KIND(CH-CHANGE-COUNT)
              MOVE CH-BF-SIZE(CH-BIDX)
                TO CH-CH-B-SIZE(CH-CHANGE-COUNT)
              MOVE CH-BF-MODE(CH-BIDX)
                TO CH-CH-B-MODE(CH-CHANGE-COUNT)
              MOVE CH-BF-SHA(CH-BIDX)
                TO CH-CH-B-SHA(CH-CHANGE-COUNT)
              MOVE CH-BF-BLOB(CH-BIDX)
                TO CH-CH-B-BLOB(CH-CHANGE-COUNT)
           ELSE
              MOVE CH-AF-LEN(CH-AIDX) TO CH-CH-LEN(CH-CHANGE-COUNT)
              IF CH-CH-LEN(CH-CHANGE-COUNT) > 0
                 MOVE CH-AF-PATH(CH-AIDX)
                   (1:CH-CH-LEN(CH-CHANGE-COUNT))
                   TO CH-CH-PATH(CH-CHANGE-COUNT)
                     (1:CH-CH-LEN(CH-CHANGE-COUNT))
              END-IF
           END-IF
           IF CH-HAS-AFTER = 1
              MOVE 1 TO CH-CH-A-EXISTS(CH-CHANGE-COUNT)
              MOVE CH-AF-KIND(CH-AIDX)
                TO CH-CH-A-KIND(CH-CHANGE-COUNT)
              MOVE CH-AF-SIZE(CH-AIDX)
                TO CH-CH-A-SIZE(CH-CHANGE-COUNT)
              MOVE CH-AF-MODE(CH-AIDX)
                TO CH-CH-A-MODE(CH-CHANGE-COUNT)
              MOVE CH-AF-SHA(CH-AIDX)
                TO CH-CH-A-SHA(CH-CHANGE-COUNT)
              MOVE CH-AF-BLOB(CH-AIDX)
                TO CH-CH-A-BLOB(CH-CHANGE-COUNT)
           END-IF
           EXIT.

       CH-RETAIN-NET-CHANGES.
           MOVE 0 TO CH-J
           PERFORM VARYING CH-I FROM 1 BY 1
              UNTIL CH-I > CH-CHANGE-COUNT
              MOVE 0 TO CH-VALID-FLAG
              IF CH-CH-B-EXISTS(CH-I) = CH-CH-A-EXISTS(CH-I)
                 IF CH-CH-B-EXISTS(CH-I) = 0
                    MOVE 1 TO CH-VALID-FLAG
                 ELSE
                    IF CH-CH-B-SIZE(CH-I) = CH-CH-A-SIZE(CH-I) AND
                       CH-CH-B-MODE(CH-I) = CH-CH-A-MODE(CH-I) AND
                       CH-CH-B-SHA(CH-I) = CH-CH-A-SHA(CH-I) AND
                       CH-CH-B-BLOB(CH-I) = CH-CH-A-BLOB(CH-I)
                       MOVE 1 TO CH-VALID-FLAG
                    END-IF
                 END-IF
              END-IF
              IF CH-VALID-FLAG = 1 AND
                 (CH-CH-B-EXISTS(CH-I) = 0 OR
                  CH-CH-B-BLOB(CH-I) = 1)
                 CONTINUE
              ELSE
                 ADD 1 TO CH-J
                 IF CH-J NOT = CH-I
                    PERFORM CH-COPY-CHANGE
                 END-IF
              END-IF
           END-PERFORM
           MOVE CH-J TO CH-CHANGE-COUNT
           EXIT.

       CH-COPY-CHANGE.
           MOVE CH-CH-PATH(CH-I) TO CH-CH-PATH(CH-J)
           MOVE CH-CH-LEN(CH-I) TO CH-CH-LEN(CH-J)
           MOVE CH-CH-B-EXISTS(CH-I) TO CH-CH-B-EXISTS(CH-J)
           MOVE CH-CH-B-KIND(CH-I) TO CH-CH-B-KIND(CH-J)
           MOVE CH-CH-B-SIZE(CH-I) TO CH-CH-B-SIZE(CH-J)
           MOVE CH-CH-B-MODE(CH-I) TO CH-CH-B-MODE(CH-J)
           MOVE CH-CH-B-SHA(CH-I) TO CH-CH-B-SHA(CH-J)
           MOVE CH-CH-B-BLOB(CH-I) TO CH-CH-B-BLOB(CH-J)
           MOVE CH-CH-A-EXISTS(CH-I) TO CH-CH-A-EXISTS(CH-J)
           MOVE CH-CH-A-KIND(CH-I) TO CH-CH-A-KIND(CH-J)
           MOVE CH-CH-A-SIZE(CH-I) TO CH-CH-A-SIZE(CH-J)
           MOVE CH-CH-A-MODE(CH-I) TO CH-CH-A-MODE(CH-J)
           MOVE CH-CH-A-SHA(CH-I) TO CH-CH-A-SHA(CH-J)
           MOVE CH-CH-A-BLOB(CH-I) TO CH-CH-A-BLOB(CH-J)
           EXIT.

       CH-SORT-CHANGES.
           IF CH-CHANGE-COUNT < 2
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING CH-SORT-I FROM 2 BY 1
              UNTIL CH-SORT-I > CH-CHANGE-COUNT
              MOVE CH-SORT-I TO CH-SORT-J
              PERFORM UNTIL CH-SORT-J <= 1
                 IF CH-CH-PATH(CH-SORT-J - 1)
                    (1:CH-CH-LEN(CH-SORT-J - 1)) <=
                    CH-CH-PATH(CH-SORT-J)
                    (1:CH-CH-LEN(CH-SORT-J))
                    EXIT PERFORM
                 END-IF
                 PERFORM CH-SWAP-CHANGE
                 SUBTRACT 1 FROM CH-SORT-J
              END-PERFORM
           END-PERFORM
           EXIT.

       CH-SWAP-CHANGE.
           MOVE CH-CH-PATH(CH-SORT-J - 1) TO CH-TC-PATH
           MOVE CH-CH-LEN(CH-SORT-J - 1) TO CH-TC-LEN
           MOVE CH-CH-B-EXISTS(CH-SORT-J - 1) TO CH-TC-B-EXISTS
           MOVE CH-CH-B-KIND(CH-SORT-J - 1) TO CH-TC-B-KIND
           MOVE CH-CH-B-SIZE(CH-SORT-J - 1) TO CH-TC-B-SIZE
           MOVE CH-CH-B-MODE(CH-SORT-J - 1) TO CH-TC-B-MODE
           MOVE CH-CH-B-SHA(CH-SORT-J - 1) TO CH-TC-B-SHA
           MOVE CH-CH-B-BLOB(CH-SORT-J - 1) TO CH-TC-B-BLOB
           MOVE CH-CH-A-EXISTS(CH-SORT-J - 1) TO CH-TC-A-EXISTS
           MOVE CH-CH-A-KIND(CH-SORT-J - 1) TO CH-TC-A-KIND
           MOVE CH-CH-A-SIZE(CH-SORT-J - 1) TO CH-TC-A-SIZE
           MOVE CH-CH-A-MODE(CH-SORT-J - 1) TO CH-TC-A-MODE
           MOVE CH-CH-A-SHA(CH-SORT-J - 1) TO CH-TC-A-SHA
           MOVE CH-CH-A-BLOB(CH-SORT-J - 1) TO CH-TC-A-BLOB
           MOVE CH-CH-PATH(CH-SORT-J) TO CH-CH-PATH(CH-SORT-J - 1)
           MOVE CH-CH-LEN(CH-SORT-J) TO CH-CH-LEN(CH-SORT-J - 1)
           MOVE CH-CH-B-EXISTS(CH-SORT-J)
             TO CH-CH-B-EXISTS(CH-SORT-J - 1)
           MOVE CH-CH-B-KIND(CH-SORT-J)
             TO CH-CH-B-KIND(CH-SORT-J - 1)
           MOVE CH-CH-B-SIZE(CH-SORT-J)
             TO CH-CH-B-SIZE(CH-SORT-J - 1)
           MOVE CH-CH-B-MODE(CH-SORT-J)
             TO CH-CH-B-MODE(CH-SORT-J - 1)
           MOVE CH-CH-B-SHA(CH-SORT-J)
             TO CH-CH-B-SHA(CH-SORT-J - 1)
           MOVE CH-CH-B-BLOB(CH-SORT-J)
             TO CH-CH-B-BLOB(CH-SORT-J - 1)
           MOVE CH-CH-A-EXISTS(CH-SORT-J)
             TO CH-CH-A-EXISTS(CH-SORT-J - 1)
           MOVE CH-CH-A-KIND(CH-SORT-J)
             TO CH-CH-A-KIND(CH-SORT-J - 1)
           MOVE CH-CH-A-SIZE(CH-SORT-J)
             TO CH-CH-A-SIZE(CH-SORT-J - 1)
           MOVE CH-CH-A-MODE(CH-SORT-J)
             TO CH-CH-A-MODE(CH-SORT-J - 1)
           MOVE CH-CH-A-SHA(CH-SORT-J)
             TO CH-CH-A-SHA(CH-SORT-J - 1)
           MOVE CH-CH-A-BLOB(CH-SORT-J)
             TO CH-CH-A-BLOB(CH-SORT-J - 1)
           MOVE CH-TC-PATH TO CH-CH-PATH(CH-SORT-J)
           MOVE CH-TC-LEN TO CH-CH-LEN(CH-SORT-J)
           MOVE CH-TC-B-EXISTS TO CH-CH-B-EXISTS(CH-SORT-J)
           MOVE CH-TC-B-KIND TO CH-CH-B-KIND(CH-SORT-J)
           MOVE CH-TC-B-SIZE TO CH-CH-B-SIZE(CH-SORT-J)
           MOVE CH-TC-B-MODE TO CH-CH-B-MODE(CH-SORT-J)
           MOVE CH-TC-B-SHA TO CH-CH-B-SHA(CH-SORT-J)
           MOVE CH-TC-B-BLOB TO CH-CH-B-BLOB(CH-SORT-J)
           MOVE CH-TC-A-EXISTS TO CH-CH-A-EXISTS(CH-SORT-J)
           MOVE CH-TC-A-KIND TO CH-CH-A-KIND(CH-SORT-J)
           MOVE CH-TC-A-SIZE TO CH-CH-A-SIZE(CH-SORT-J)
           MOVE CH-TC-A-MODE TO CH-CH-A-MODE(CH-SORT-J)
           MOVE CH-TC-A-SHA TO CH-CH-A-SHA(CH-SORT-J)
           MOVE CH-TC-A-BLOB TO CH-CH-A-BLOB(CH-SORT-J)
           EXIT.

       CH-BUILD-CHANGED-JSON.
           MOVE SPACES TO CH-JSON
           MOVE 1 TO CH-JSONPTR
           MOVE '{"kind":"changed","id":' TO CH-LIT
           PERFORM CH-APPEND-LIT
           MOVE CH-ID-IN TO CH-ESC-SRC
           MOVE CH-IDLEN TO CH-ESC-SRCLEN
           PERFORM CH-APPEND-ESCAPED
           MOVE ',"files":[' TO CH-LIT
           PERFORM CH-APPEND-LIT
           PERFORM VARYING CH-I FROM 1 BY 1
              UNTIL CH-I > CH-CHANGE-COUNT OR CH-FAIL = 1
              IF CH-I > 1
                 MOVE "," TO CH-LIT
                 PERFORM CH-APPEND-LIT
              END-IF
              MOVE '{"path":' TO CH-LIT
              PERFORM CH-APPEND-LIT
              MOVE CH-CH-PATH(CH-I) TO CH-ESC-SRC
              MOVE CH-CH-LEN(CH-I) TO CH-ESC-SRCLEN
              PERFORM CH-APPEND-ESCAPED
              MOVE ',"before":' TO CH-LIT
              PERFORM CH-APPEND-LIT
              IF CH-CH-B-EXISTS(CH-I) = 1
                 MOVE CH-CH-B-BLOB(CH-I) TO CH-SAVED-BLOB
                 MOVE CH-CH-B-SHA(CH-I) TO CH-SAVED-SHA
                 MOVE CH-CH-B-SIZE(CH-I) TO CH-SAVED-SIZE
                 MOVE CH-CH-B-MODE(CH-I) TO CH-SAVED-MODE
                 PERFORM CH-APPEND-SAVED
              ELSE
                 MOVE "null" TO CH-LIT
                 PERFORM CH-APPEND-LIT
              END-IF
              MOVE ',"after":' TO CH-LIT
              PERFORM CH-APPEND-LIT
              IF CH-CH-A-EXISTS(CH-I) = 1
                 MOVE CH-CH-A-BLOB(CH-I) TO CH-SAVED-BLOB
                 MOVE CH-CH-A-SHA(CH-I) TO CH-SAVED-SHA
                 MOVE CH-CH-A-SIZE(CH-I) TO CH-SAVED-SIZE
                 MOVE CH-CH-A-MODE(CH-I) TO CH-SAVED-MODE
                 PERFORM CH-APPEND-SAVED
              ELSE
                 MOVE "null" TO CH-LIT
                 PERFORM CH-APPEND-LIT
              END-IF
              MOVE ',"added":0,"removed":0,"patch":""}' TO CH-LIT
              PERFORM CH-APPEND-LIT
           END-PERFORM
           MOVE "]}" TO CH-LIT
           PERFORM CH-APPEND-LIT
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           COMPUTE CH-JSONLEN = CH-JSONPTR - 1
           EXIT.

       CH-APPEND-SAVED.
           IF CH-SAVED-BLOB = 1
              MOVE '{"blob":' TO CH-LIT
              PERFORM CH-APPEND-LIT
              MOVE CH-SAVED-SHA TO CH-ESC-SRC
              MOVE 64 TO CH-ESC-SRCLEN
              PERFORM CH-APPEND-ESCAPED
              MOVE ',"len":' TO CH-LIT
              PERFORM CH-APPEND-LIT
           ELSE
              MOVE '{"len":' TO CH-LIT
              PERFORM CH-APPEND-LIT
           END-IF
           MOVE CH-SAVED-SIZE TO CH-NUM-VAL
           PERFORM CH-APPEND-NUM
           MOVE ',"mode":' TO CH-LIT
           PERFORM CH-APPEND-LIT
           MOVE CH-SAVED-MODE TO CH-NUM-VAL
           PERFORM CH-APPEND-NUM
           MOVE "}" TO CH-LIT
           PERFORM CH-APPEND-LIT
           EXIT.

       CH-APPEND-ESCAPED.
           MOVE SPACES TO CH-ESC
           MOVE 0 TO CH-ESCLEN
           CALL "JSON-ESCAPE" USING CH-ESC-SRC CH-ESC-SRCLEN
             CH-ESC CH-ESCMAX CH-ESCLEN CH-JERR
           IF CH-JERR NOT = SPACES
              MOVE 1 TO CH-FAIL
              MOVE "cannot escape change text" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE '"' TO CH-LIT
           PERFORM CH-APPEND-LIT
           PERFORM CH-APPEND-RAW
           MOVE '"' TO CH-LIT
           PERFORM CH-APPEND-LIT
           EXIT.

       CH-APPEND-LIT.
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO CH-LITLEN
           PERFORM VARYING CH-K FROM 1024 BY -1
              UNTIL CH-K < 1
              IF CH-LIT(CH-K:1) NOT = SPACE
                 MOVE CH-K TO CH-LITLEN
                 EXIT PERFORM
              END-IF
           END-PERFORM
           IF CH-LITLEN = 0
              EXIT PARAGRAPH
           END-IF
           IF CH-JSONPTR + CH-LITLEN - 1 > 4194304
              MOVE 1 TO CH-FAIL
              MOVE "resource_limit: change record too large" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE CH-LIT(1:CH-LITLEN)
             TO CH-JSON(CH-JSONPTR:CH-LITLEN)
           ADD CH-LITLEN TO CH-JSONPTR
           EXIT.

       CH-APPEND-RAW.
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF CH-ESCLEN = 0
              EXIT PARAGRAPH
           END-IF
           IF CH-JSONPTR + CH-ESCLEN - 1 > 4194304
              MOVE 1 TO CH-FAIL
              MOVE "resource_limit: change record too large" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE CH-ESC(1:CH-ESCLEN)
             TO CH-JSON(CH-JSONPTR:CH-ESCLEN)
           ADD CH-ESCLEN TO CH-JSONPTR
           EXIT.

       CH-APPEND-NUM.
           MOVE CH-NUM-VAL TO CH-FMT-D
           MOVE CH-FMT-D TO CH-FMT-X
           MOVE FUNCTION TRIM(CH-FMT-X) TO CH-FMT-X2
           MOVE 0 TO CH-NUMLEN
           PERFORM VARYING CH-K FROM 1 BY 1 UNTIL CH-K > 18
              IF CH-FMT-X2(CH-K:1) = SPACE
                 EXIT PERFORM
              END-IF
              ADD 1 TO CH-NUMLEN
           END-PERFORM
           MOVE CH-NUMLEN TO CH-LITLEN
           MOVE SPACES TO CH-LIT
           IF CH-NUMLEN > 0
              MOVE CH-FMT-X2(1:CH-NUMLEN) TO CH-LIT(1:CH-NUMLEN)
           END-IF
           PERFORM CH-APPEND-LIT
           EXIT.

       CH-UNDO.
           MOVE 0 TO CH-TARGET-FOUND CH-COMMAND-COUNT
           MOVE 0 TO CH-CHANGE-COUNT CH-UNDO-DOUBT
           MOVE 0 TO CH-UNDO-DOUBT-RECORDED
           MOVE 0 TO CH-FOR-LEAD CH-ANSWERED
           MOVE SPACES TO CH-UNDO-DOUBT-MSG
           MOVE 1 TO CH-RESULT-PTR
           MOVE SPACES TO L-RESULT
           PERFORM CH-LOAD-JOURNAL
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM CH-FIND-TARGET-TURN
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF CH-TARGET-FOUND NOT = 1
              MOVE 1 TO CH-FAIL
              MOVE "there are no changes left to undo in this thread"
                TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           PERFORM UNTIL CH-TST-TOP = 0 OR CH-FAIL = 1
              MOVE CH-TST-START(CH-TST-TOP) TO CH-TARGET-START
              MOVE CH-TST-ASKED(CH-TST-TOP) TO CH-TARGET-ASKED
              MOVE CH-TST-END(CH-TST-TOP) TO CH-TARGET-END
              MOVE CH-TST-FORLEAD(CH-TST-TOP) TO CH-FOR-LEAD
              MOVE 0 TO CH-UNDO-DOUBT CH-COMMAND-COUNT
              MOVE 0 TO CH-CHANGE-COUNT CH-UNDO-DOUBT-RECORDED
              MOVE SPACES TO CH-UNDO-DOUBT-MSG
              PERFORM CH-READ-ASKED
              IF CH-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
              PERFORM CH-LOAD-UNDO-CHANGES
              IF CH-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
              IF CH-CHANGE-COUNT > 0
                 EXIT PERFORM
              END-IF
              SUBTRACT 1 FROM CH-TST-TOP
           END-PERFORM
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF CH-TST-TOP = 0
              MOVE 1 TO CH-FAIL
              MOVE "there are no changes left to undo in this thread"
                TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           IF CH-FOR-LEAD = 1
              MOVE 1 TO CH-FAIL
              MOVE SPACES TO CH-ERR
              STRING "changes that a subagent made for its lead "
                "can only be undone in the lead's thread"
                DELIMITED BY SIZE INTO CH-ERR
              END-STRING
              EXIT PARAGRAPH
           END-IF
           PERFORM CH-LOAD-TURN-WRITES
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM CH-SORT-CHANGES
           PERFORM CH-UNDO-PREFLIGHT
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM CH-UNDO-APPLY
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM CH-BUILD-UNDONE-JSON
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO CH-SHA-OUT CH-ERR
           CALL "JOURNAL-APPEND" USING L-THREAD L-THREADLEN
             CH-JSON CH-JSONLEN CH-SHA-OUT CH-ERR
           IF CH-ERR NOT = SPACES
              MOVE 1 TO CH-FAIL
              MOVE CH-ERR TO CH-ERR
           END-IF
           EXIT.

       CH-LOAD-JOURNAL.
           MOVE SPACES TO CH-REC-ERR CH-TAILDET
           MOVE 0 TO CH-TAILCODE CH-TAILOFF
           CALL "JOURNAL-READ" USING L-THREAD L-THREADLEN
             CH-REC-ERR CH-TAILCODE CH-TAILOFF CH-TAILDET
           IF CH-REC-ERR NOT = SPACES
              MOVE 1 TO CH-FAIL
              MOVE "cannot read journal" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           IF CH-TAILCODE NOT = 0
              MOVE 1 TO CH-FAIL
              MOVE "the last record is incomplete or corrupt"
                TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           CALL "JOURNAL-RECORD-COUNT" USING CH-REC-COUNT
           EXIT.

       CH-LOAD-TURN-WRITES.
           MOVE 0 TO CH-WRITES-COUNT CH-WD-COUNT
           PERFORM VARYING CH-REC-I FROM 1 BY 1
              UNTIL CH-REC-I > CH-TARGET-END OR CH-FAIL = 1
              CALL "JOURNAL-RECORD-KIND" USING CH-REC-I CH-REC-KIND
              IF CH-REC-KIND = 2
                 PERFORM CH-LOAD-TERMS-WRITES
              ELSE
                 IF CH-REC-KIND = 7 AND
                    CH-REC-I >= CH-TARGET-START
                    PERFORM CH-ADD-TURN-WRITES
                 END-IF
              END-IF
           END-PERFORM
           EXIT.

       CH-LOAD-TERMS-WRITES.
           MOVE 0 TO CH-WD-COUNT
           PERFORM CH-LOAD-RECORD
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CH-ROOT TO CH-NODE
           MOVE "writes" TO CH-KEY
           MOVE 6 TO CH-KEYLEN
           CALL "JSON-FIND" USING CH-NODE CH-KEY CH-KEYLEN CH-CHILD
           IF CH-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING CH-CHILD CH-TYPE
           IF CH-TYPE NOT = 2
              MOVE 1 TO CH-FAIL
              MOVE "invalid recorded writes" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-ARRAY-COUNT" USING CH-CHILD CH-CNT
           IF CH-CNT > 32
              MOVE 1 TO CH-FAIL
              MOVE "resource_limit: too many writable roots"
                TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE CH-CHILD TO CH-CHILD2
           PERFORM VARYING CH-I FROM 1 BY 1
              UNTIL CH-I > CH-CNT OR CH-FAIL = 1
              CALL "JSON-ARRAY-AT" USING CH-CHILD2 CH-I CH-ITEM
              MOVE SPACES TO CH-JERR
              CALL "JSON-GET-STRING" USING CH-ITEM CH-STR
                1048576 CH-STRLEN CH-JERR
              IF CH-JERR NOT = SPACES OR
                 CH-STRLEN > 4096 OR CH-STRLEN < 1 OR
                 CH-STR(1:1) NOT = "/"
                 MOVE 1 TO CH-FAIL
                 MOVE "invalid writable root" TO CH-ERR
                 EXIT PARAGRAPH
              END-IF
              PERFORM CH-NORMALIZE-WRITE-PATH
              IF CH-STRLEN < 1
                 MOVE 1 TO CH-FAIL
                 MOVE "invalid writable root" TO CH-ERR
                 EXIT PARAGRAPH
              END-IF
              ADD 1 TO CH-WD-COUNT
              MOVE CH-STRLEN TO CH-WD-LEN(CH-WD-COUNT)
              MOVE CH-STR(1:CH-STRLEN)
                TO CH-WD-PATH(CH-WD-COUNT)(1:CH-STRLEN)
           END-PERFORM
           EXIT.

       CH-ADD-TURN-WRITES.
           PERFORM VARYING CH-I FROM 1 BY 1
              UNTIL CH-I > CH-WD-COUNT OR CH-FAIL = 1
              MOVE 0 TO CH-VALID-FLAG
              PERFORM VARYING CH-J FROM 1 BY 1
                 UNTIL CH-J > CH-WRITES-COUNT OR CH-VALID-FLAG = 1
                 IF CH-WR-LEN(CH-J) = CH-WD-LEN(CH-I) AND
                    CH-WR-PATH(CH-J)(1:CH-WR-LEN(CH-J)) =
                    CH-WD-PATH(CH-I)(1:CH-WD-LEN(CH-I))
                    MOVE 1 TO CH-VALID-FLAG
                 END-IF
              END-PERFORM
              IF CH-VALID-FLAG = 0
                 IF CH-WRITES-COUNT >= 32
                    MOVE 1 TO CH-FAIL
                    MOVE "resource_limit: too many writable roots"
                      TO CH-ERR
                    EXIT PARAGRAPH
                 END-IF
                 ADD 1 TO CH-WRITES-COUNT
                 MOVE CH-WD-LEN(CH-I)
                   TO CH-WR-LEN(CH-WRITES-COUNT)
                 MOVE CH-WD-PATH(CH-I)(1:CH-WD-LEN(CH-I))
                   TO CH-WR-PATH(CH-WRITES-COUNT)
                   (1:CH-WD-LEN(CH-I))
              END-IF
           END-PERFORM
           EXIT.

       CH-SET-ANSWERED.
           PERFORM CH-LOAD-RECORD
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CH-ROOT TO CH-NODE
           MOVE "outcome" TO CH-KEY
           MOVE 7 TO CH-KEYLEN
           CALL "JSON-FIND" USING CH-NODE CH-KEY CH-KEYLEN CH-CHILD
           IF CH-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING CH-CHILD CH-TYPE
           IF CH-TYPE NOT = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CH-CHILD TO CH-NODE
           MOVE "outcome" TO CH-KEY
           MOVE 7 TO CH-KEYLEN
           CALL "JSON-FIND" USING CH-NODE CH-KEY CH-KEYLEN CH-CHILD
           IF CH-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO CH-JERR
           CALL "JSON-GET-STRING" USING CH-CHILD CH-STR
             1048576 CH-STRLEN CH-JERR
           IF CH-JERR NOT = SPACES OR CH-STRLEN NOT = 5
              EXIT PARAGRAPH
           END-IF
           IF CH-STR(1:5) NOT = "model"
              EXIT PARAGRAPH
           END-IF
           MOVE 0 TO CH-ANSWERED
           MOVE "status" TO CH-KEY
           MOVE 6 TO CH-KEYLEN
           CALL "JSON-FIND" USING CH-NODE CH-KEY CH-KEYLEN CH-CHILD
           IF CH-CHILD = 0
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO CH-JERR
           CALL "JSON-GET-STRING" USING CH-CHILD CH-STR
             1048576 CH-STRLEN CH-JERR
           IF CH-JERR NOT = SPACES OR CH-STRLEN NOT = 9
              EXIT PARAGRAPH
           END-IF
           IF CH-STR(1:9) NOT = "completed"
              EXIT PARAGRAPH
           END-IF
           MOVE "tool_calls" TO CH-KEY
           MOVE 10 TO CH-KEYLEN
           CALL "JSON-FIND" USING CH-NODE CH-KEY CH-KEYLEN CH-CHILD
           IF CH-CHILD = 0
              MOVE 1 TO CH-ANSWERED
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING CH-CHILD CH-TYPE
           IF CH-TYPE = 2
              CALL "JSON-ARRAY-COUNT" USING CH-CHILD CH-CNT
              IF CH-CNT = 0
                 MOVE 1 TO CH-ANSWERED
              END-IF
           END-IF
           EXIT.

       CH-SAY-PROPERTIES.
           MOVE 0 TO CH-SAY-NOTE
           MOVE 0 TO CH-SAY-FORLEAD
           PERFORM CH-LOAD-RECORD
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CH-ROOT TO CH-NODE
           MOVE "note" TO CH-KEY
           MOVE 4 TO CH-KEYLEN
           CALL "JSON-FIND" USING CH-NODE CH-KEY CH-KEYLEN CH-CHILD
           IF CH-CHILD > 0
              CALL "JSON-TYPE" USING CH-CHILD CH-TYPE
              IF CH-TYPE NOT = 7
                 MOVE 1 TO CH-SAY-NOTE
              END-IF
           END-IF
           MOVE CH-ROOT TO CH-NODE
           MOVE "by" TO CH-KEY
           MOVE 2 TO CH-KEYLEN
           CALL "JSON-FIND" USING CH-NODE CH-KEY CH-KEYLEN CH-CHILD
           IF CH-CHILD > 0
              CALL "JSON-GET-STRING" USING CH-CHILD CH-STR
                1048576 CH-STRLEN CH-JERR
              IF CH-JERR = SPACES AND CH-STRLEN = 4
                 IF CH-STR(1:4) = "lead"
                    MOVE 1 TO CH-SAY-FORLEAD
                 END-IF
              END-IF
           END-IF
           EXIT.

       CH-CHANGED-HAS-FILES.
           MOVE 0 TO CH-VALID-FLAG
           PERFORM CH-LOAD-RECORD
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CH-ROOT TO CH-NODE
           MOVE "doubt" TO CH-KEY
           MOVE 5 TO CH-KEYLEN
           CALL "JSON-FIND" USING CH-NODE CH-KEY CH-KEYLEN CH-CHILD
           IF CH-CHILD > 0
              CALL "JSON-TYPE" USING CH-CHILD CH-TYPE
              IF CH-TYPE = 3
                 MOVE SPACES TO CH-JERR
                 CALL "JSON-GET-STRING" USING CH-CHILD CH-STR
                   1048576 CH-STRLEN CH-JERR
                 IF CH-JERR NOT = SPACES
                    MOVE 1 TO CH-FAIL
                    MOVE "invalid changed record" TO CH-ERR
                    EXIT PARAGRAPH
                 END-IF
              ELSE
                 IF CH-TYPE NOT = 7
                    MOVE 1 TO CH-FAIL
                    MOVE "invalid changed record" TO CH-ERR
                    EXIT PARAGRAPH
                 END-IF
              END-IF
           END-IF
           MOVE CH-ROOT TO CH-NODE
           MOVE "files" TO CH-KEY
           MOVE 5 TO CH-KEYLEN
           CALL "JSON-FIND" USING CH-NODE CH-KEY CH-KEYLEN CH-CHILD
           IF CH-CHILD = 0
              MOVE 1 TO CH-FAIL
              MOVE "invalid changed record files" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING CH-CHILD CH-TYPE
           IF CH-TYPE NOT = 2
              MOVE 1 TO CH-FAIL
              MOVE "invalid changed record files" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-ARRAY-COUNT" USING CH-CHILD CH-CNT
           IF CH-CNT > 0
              MOVE 1 TO CH-VALID-FLAG
           END-IF
           EXIT.

       CH-FIND-TARGET-TURN.
           MOVE 0 TO CH-SAY-START CH-SAY-ASKED CH-CUR-PUSHED
           MOVE 0 TO CH-TST-TOP
           MOVE 0 TO CH-CUR-FORLEAD CH-FOR-LEAD CH-ANSWERED
           MOVE 0 TO CH-TARGET-FOUND
           PERFORM VARYING CH-REC-I FROM 1 BY 1
              UNTIL CH-REC-I > CH-REC-COUNT OR CH-FAIL = 1
              CALL "JOURNAL-RECORD-KIND" USING CH-REC-I CH-REC-KIND
              IF CH-REC-KIND = 5
                 PERFORM CH-SET-ANSWERED
              ELSE
                 IF CH-REC-KIND = 3
                    PERFORM CH-SAY-PROPERTIES
                    IF CH-FAIL = 1
                       EXIT PARAGRAPH
                    END-IF
                    IF CH-SAY-NOTE = 0 OR CH-ANSWERED = 1
                       IF CH-CUR-PUSHED = 1
                          COMPUTE CH-CLOSE-END = CH-REC-I - 1
                          PERFORM CH-CLOSE-CURRENT-TURN
                       END-IF
                       MOVE CH-REC-I TO CH-SAY-START
                       MOVE CH-REC-I TO CH-SAY-ASKED
                       MOVE CH-SAY-FORLEAD TO CH-CUR-FORLEAD
                    END-IF
                 ELSE
                    IF CH-REC-KIND = 7
                       PERFORM CH-CHANGED-HAS-FILES
                       IF CH-FAIL = 1
                          EXIT PARAGRAPH
                       END-IF
                       IF CH-VALID-FLAG = 1
                          IF CH-CUR-PUSHED = 0
                             IF CH-TST-TOP >= 64
                                MOVE 1 TO CH-FAIL
                                MOVE "resource_limit: too many turns"
                                  TO CH-ERR
                                EXIT PARAGRAPH
                             END-IF
                             ADD 1 TO CH-TST-TOP
                             MOVE CH-SAY-START
                               TO CH-TST-START(CH-TST-TOP)
                             MOVE CH-SAY-ASKED
                               TO CH-TST-ASKED(CH-TST-TOP)
                             MOVE 0 TO CH-TST-END(CH-TST-TOP)
                             MOVE CH-CUR-FORLEAD
                               TO CH-TST-FORLEAD(CH-TST-TOP)
                             MOVE 0 TO CH-CHANGE-COUNT
                             MOVE 0 TO CH-COMMAND-COUNT
                             MOVE 0 TO CH-UNDO-DOUBT
                             MOVE 0 TO CH-UNDO-DOUBT-RECORDED
                             MOVE SPACES TO CH-UNDO-DOUBT-MSG
                             MOVE 1 TO CH-CUR-PUSHED
                          END-IF
                          PERFORM CH-LOAD-UNDO-CHANGED
                       END-IF
                    ELSE
                       IF CH-REC-KIND = 10
                          IF CH-CUR-PUSHED = 1
                             COMPUTE CH-CLOSE-END = CH-REC-I - 1
                             PERFORM CH-CLOSE-CURRENT-TURN
                          END-IF
                          IF CH-TST-TOP > 0
                             SUBTRACT 1 FROM CH-TST-TOP
                          END-IF
                          MOVE 0 TO CH-CUR-PUSHED
                          COMPUTE CH-SAY-START = CH-REC-I + 1
                          MOVE 0 TO CH-SAY-ASKED CH-CUR-FORLEAD
                       END-IF
                    END-IF
                 END-IF
              END-IF
           END-PERFORM
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF CH-CUR-PUSHED = 1
              MOVE CH-REC-COUNT TO CH-CLOSE-END
              PERFORM CH-CLOSE-CURRENT-TURN
           END-IF
           IF CH-TST-TOP > 0
              MOVE CH-TST-START(CH-TST-TOP) TO CH-TARGET-START
              MOVE CH-TST-ASKED(CH-TST-TOP) TO CH-TARGET-ASKED
              MOVE CH-TST-END(CH-TST-TOP) TO CH-TARGET-END
              MOVE CH-TST-FORLEAD(CH-TST-TOP) TO CH-FOR-LEAD
              MOVE 1 TO CH-TARGET-FOUND
           END-IF
           EXIT.

       CH-CLOSE-CURRENT-TURN.
           IF CH-CHANGE-COUNT = 0
              IF CH-TST-TOP > 0
                 SUBTRACT 1 FROM CH-TST-TOP
              END-IF
           ELSE
              MOVE CH-CLOSE-END TO CH-TST-END(CH-TST-TOP)
           END-IF
           MOVE 0 TO CH-CUR-PUSHED
           EXIT.

       CH-READ-ASKED.
           IF CH-TARGET-ASKED = 0
              MOVE SPACES TO CH-ASKED
              MOVE 0 TO CH-ASKEDLEN
              EXIT PARAGRAPH
           END-IF
           MOVE CH-TARGET-ASKED TO CH-REC-I
           PERFORM CH-LOAD-RECORD
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CH-ROOT TO CH-NODE
           MOVE "text" TO CH-KEY
           MOVE 4 TO CH-KEYLEN
           CALL "JSON-FIND" USING CH-NODE CH-KEY CH-KEYLEN CH-CHILD
           IF CH-CHILD = 0
              MOVE 1 TO CH-FAIL
              MOVE "cannot read turn message" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO CH-JERR
           MOVE 0 TO CH-TEXTLEN
           CALL "JSON-GET-STRING" USING CH-CHILD CH-TEXT
             1048576 CH-TEXTLEN CH-JERR
           IF CH-JERR NOT = SPACES
              MOVE 1 TO CH-FAIL
              MOVE "cannot read turn message" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           PERFORM CH-FIRST-WORDS
           EXIT.

       CH-FIRST-WORDS.
           MOVE SPACES TO CH-ASKED
           MOVE 0 TO CH-ASKEDLEN
           IF CH-TEXTLEN <= 0
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO CH-FW-I
           PERFORM UNTIL CH-FW-I > CH-TEXTLEN
              PERFORM CH-FW-SKIP-SPACE
              IF CH-FW-I > CH-TEXTLEN
                 EXIT PERFORM
              END-IF
              MOVE CH-FW-I TO CH-FW-START
              PERFORM UNTIL CH-FW-I > CH-TEXTLEN
                 MOVE CH-TEXT(CH-FW-I:1) TO CH-FW-CH
                 MOVE FUNCTION ORD(CH-FW-CH) TO CH-FW-ORD
                 IF CH-FW-ORD <= 33
                    EXIT PERFORM
                 END-IF
                 ADD 1 TO CH-FW-I
              END-PERFORM
              COMPUTE CH-FW-WLEN = CH-FW-I - CH-FW-START
              IF CH-ASKEDLEN + CH-FW-WLEN > 27
                 IF CH-ASKEDLEN = 0
                    MOVE CH-TEXT(CH-FW-START:27) TO CH-ASKED(1:27)
                    MOVE 27 TO CH-ASKEDLEN
                 END-IF
                 MOVE X"20E280A6" TO CH-ASKED(CH-ASKEDLEN + 1:4)
                 ADD 4 TO CH-ASKEDLEN
                 EXIT PERFORM
              END-IF
              IF CH-ASKEDLEN > 0
                 MOVE " " TO CH-ASKED(CH-ASKEDLEN + 1:1)
                 ADD 1 TO CH-ASKEDLEN
              END-IF
              IF CH-FW-WLEN > 0
                 MOVE CH-TEXT(CH-FW-START:CH-FW-WLEN)
                   TO CH-ASKED(CH-ASKEDLEN + 1:CH-FW-WLEN)
                 ADD CH-FW-WLEN TO CH-ASKEDLEN
              END-IF
           END-PERFORM
           EXIT.

       CH-FW-SKIP-SPACE.
           PERFORM UNTIL CH-FW-I > CH-TEXTLEN
              MOVE CH-TEXT(CH-FW-I:1) TO CH-FW-CH
              MOVE FUNCTION ORD(CH-FW-CH) TO CH-FW-ORD
              IF CH-FW-ORD > 33
                 EXIT PERFORM
              END-IF
              ADD 1 TO CH-FW-I
           END-PERFORM
           EXIT.

       CH-LOAD-UNDO-CHANGES.
           MOVE 0 TO CH-COMMAND-COUNT CH-CHANGE-COUNT
           PERFORM VARYING CH-REC-I FROM CH-TARGET-START BY 1
              UNTIL CH-REC-I > CH-TARGET-END OR CH-FAIL = 1
              CALL "JOURNAL-RECORD-KIND" USING CH-REC-I CH-REC-KIND
              IF CH-REC-KIND = 7
                 PERFORM CH-LOAD-UNDO-CHANGED
              END-IF
           END-PERFORM
           EXIT.

       CH-LOAD-UNDO-CHANGED.
           PERFORM CH-LOAD-RECORD
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CH-ROOT TO CH-NODE
           MOVE "id" TO CH-KEY
           MOVE 2 TO CH-KEYLEN
           CALL "JSON-FIND" USING CH-NODE CH-KEY CH-KEYLEN CH-CHILD
           IF CH-CHILD = 0
              MOVE 1 TO CH-FAIL
              MOVE "invalid changed record" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           IF CH-COMMAND-COUNT >= 64
              MOVE 1 TO CH-FAIL
              MOVE "resource_limit: too many changed commands"
                TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           ADD 1 TO CH-COMMAND-COUNT
           MOVE SPACES TO CH-CMD-ID(CH-COMMAND-COUNT)
           MOVE 0 TO CH-CMD-IDLEN(CH-COMMAND-COUNT)
           MOVE SPACES TO CH-JERR
           CALL "JSON-GET-STRING" USING CH-CHILD
             CH-CMD-ID(CH-COMMAND-COUNT) 256
             CH-CMD-IDLEN(CH-COMMAND-COUNT) CH-JERR
           IF CH-JERR NOT = SPACES
              MOVE 1 TO CH-FAIL
              MOVE "invalid changed record id" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE CH-ROOT TO CH-NODE
           MOVE "doubt" TO CH-KEY
           MOVE 5 TO CH-KEYLEN
           CALL "JSON-FIND" USING CH-NODE CH-KEY CH-KEYLEN CH-CHILD
           IF CH-CHILD > 0
              CALL "JSON-TYPE" USING CH-CHILD CH-TYPE
              IF CH-TYPE = 3
                 MOVE SPACES TO CH-JERR
                 CALL "JSON-GET-STRING" USING CH-CHILD CH-STR
                   1048576 CH-STRLEN CH-JERR
                 IF CH-JERR NOT = SPACES
                    MOVE 1 TO CH-FAIL
                    MOVE "invalid changed record" TO CH-ERR
                    EXIT PARAGRAPH
                 END-IF
                 IF CH-UNDO-DOUBT = 0
                    IF CH-STRLEN > 0
                       IF CH-STRLEN > 512
                          MOVE CH-STR(1:512) TO CH-UNDO-DOUBT-MSG
                       ELSE
                          MOVE CH-STR(1:CH-STRLEN)
                            TO CH-UNDO-DOUBT-MSG
                       END-IF
                    END-IF
                    MOVE 1 TO CH-UNDO-DOUBT-RECORDED
                    MOVE 1 TO CH-UNDO-DOUBT
                 END-IF
              ELSE
                 IF CH-TYPE NOT = 7
                    MOVE 1 TO CH-FAIL
                    MOVE "invalid changed record" TO CH-ERR
                    EXIT PARAGRAPH
                 END-IF
              END-IF
           END-IF
           MOVE CH-ROOT TO CH-NODE
           MOVE "files" TO CH-KEY
           MOVE 5 TO CH-KEYLEN
           CALL "JSON-FIND" USING CH-NODE CH-KEY CH-KEYLEN CH-CHILD
           IF CH-CHILD = 0
              MOVE 1 TO CH-FAIL
              MOVE "invalid changed record files" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING CH-CHILD CH-TYPE
           IF CH-TYPE NOT = 2
              MOVE 1 TO CH-FAIL
              MOVE "invalid changed record files" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE CH-CHILD TO CH-CHILD2
           CALL "JSON-ARRAY-COUNT" USING CH-CHILD2 CH-CNT
           PERFORM VARYING CH-I FROM 1 BY 1
              UNTIL CH-I > CH-CNT OR CH-FAIL = 1
              CALL "JSON-ARRAY-AT" USING CH-CHILD2 CH-I CH-ITEM
              PERFORM CH-LOAD-UNDO-CHANGE-ITEM
           END-PERFORM
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM CH-RETAIN-NET-CHANGES
           EXIT.

       CH-LOAD-UNDO-CHANGE-ITEM.
           MOVE SPACES TO CH-PATH
           MOVE 0 TO CH-PATHLEN
           MOVE CH-ITEM TO CH-NODE
           MOVE "path" TO CH-KEY
           MOVE 4 TO CH-KEYLEN
           CALL "JSON-FIND" USING CH-NODE CH-KEY CH-KEYLEN CH-CHILD
           IF CH-CHILD = 0
              MOVE 1 TO CH-FAIL
              MOVE "invalid change path" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO CH-JERR
           CALL "JSON-GET-STRING" USING CH-CHILD CH-STR
             1048576 CH-STRLEN CH-JERR
           IF CH-JERR NOT = SPACES OR CH-STRLEN > 4096
              MOVE 1 TO CH-FAIL
              MOVE "invalid change path" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE CH-STRLEN TO CH-PATHLEN
           IF CH-STRLEN > 0
              MOVE CH-STR(1:CH-STRLEN) TO CH-PATH(1:CH-STRLEN)
           END-IF
           MOVE 0 TO CH-UB-EXISTS CH-UB-LEN CH-UB-MODE CH-UB-BLOB
           MOVE 0 TO CH-UA-EXISTS CH-UA-LEN CH-UA-MODE CH-UA-BLOB
           MOVE SPACES TO CH-UB-SHA CH-UA-SHA
           MOVE CH-ITEM TO CH-NODE
           MOVE "before" TO CH-KEY
           MOVE 6 TO CH-KEYLEN
           CALL "JSON-FIND" USING CH-NODE CH-KEY CH-KEYLEN CH-CHILD
           IF CH-CHILD = 0
              MOVE 1 TO CH-FAIL
              MOVE "invalid changed record" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           PERFORM CH-PARSE-SAVED-FILE
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CH-TMP-EXISTS TO CH-UB-EXISTS
           MOVE CH-TMP-LEN TO CH-UB-LEN
           MOVE CH-TMP-MODE TO CH-UB-MODE
           MOVE CH-TMP-SHA TO CH-UB-SHA
           MOVE CH-BLOB-STORED TO CH-UB-BLOB
           MOVE CH-ITEM TO CH-NODE
           MOVE "after" TO CH-KEY
           MOVE 5 TO CH-KEYLEN
           CALL "JSON-FIND" USING CH-NODE CH-KEY CH-KEYLEN CH-CHILD
           IF CH-CHILD = 0
              MOVE 1 TO CH-FAIL
              MOVE "invalid changed record" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           PERFORM CH-PARSE-SAVED-FILE
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CH-TMP-EXISTS TO CH-UA-EXISTS
           MOVE CH-TMP-LEN TO CH-UA-LEN
           MOVE CH-TMP-MODE TO CH-UA-MODE
           MOVE CH-TMP-SHA TO CH-UA-SHA
           MOVE CH-BLOB-STORED TO CH-UA-BLOB
           MOVE CH-ITEM TO CH-NODE
           MOVE "added" TO CH-KEY
           MOVE 5 TO CH-KEYLEN
           CALL "JSON-FIND" USING CH-NODE CH-KEY CH-KEYLEN CH-CHILD
           IF CH-CHILD = 0
              MOVE 1 TO CH-FAIL
              MOVE "invalid changed record" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-INT" USING CH-CHILD CH-CH-VAL CH-CH-OK
           IF CH-CH-OK NOT = 1 OR CH-CH-VAL < 0
              MOVE 1 TO CH-FAIL
              MOVE "invalid changed record" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE "removed" TO CH-KEY
           MOVE 7 TO CH-KEYLEN
           CALL "JSON-FIND" USING CH-NODE CH-KEY CH-KEYLEN CH-CHILD
           IF CH-CHILD = 0
              MOVE 1 TO CH-FAIL
              MOVE "invalid changed record" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-INT" USING CH-CHILD CH-CH-VAL CH-CH-OK
           IF CH-CH-OK NOT = 1 OR CH-CH-VAL < 0
              MOVE 1 TO CH-FAIL
              MOVE "invalid changed record" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE "patch" TO CH-KEY
           MOVE 5 TO CH-KEYLEN
           CALL "JSON-FIND" USING CH-NODE CH-KEY CH-KEYLEN CH-CHILD
           IF CH-CHILD = 0
              MOVE 1 TO CH-FAIL
              MOVE "invalid changed record" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-TYPE" USING CH-CHILD CH-TYPE
           IF CH-TYPE NOT = 3
              MOVE 1 TO CH-FAIL
              MOVE "invalid changed record" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO CH-JERR
           CALL "JSON-GET-STRING" USING CH-CHILD CH-STR
             1048576 CH-STRLEN CH-JERR
           IF CH-JERR NOT = SPACES
              MOVE 1 TO CH-FAIL
              MOVE "invalid changed record" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           PERFORM CH-MERGE-UNDO-CHANGE
           EXIT.

       CH-PARSE-SAVED-FILE.
           CALL "JSON-TYPE" USING CH-CHILD CH-TYPE
           MOVE 0 TO CH-TMP-EXISTS CH-TMP-LEN CH-TMP-MODE
           MOVE 0 TO CH-BLOB-STORED
           MOVE SPACES TO CH-TMP-SHA
           IF CH-TYPE = 7
              MOVE 0 TO CH-TMP-EXISTS
              EXIT PARAGRAPH
           END-IF
           IF CH-TYPE NOT = 1
              MOVE 1 TO CH-FAIL
              MOVE "invalid saved file" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO CH-TMP-EXISTS
           MOVE CH-CHILD TO CH-NODE
           MOVE "len" TO CH-KEY
           MOVE 3 TO CH-KEYLEN
           CALL "JSON-FIND" USING CH-NODE CH-KEY CH-KEYLEN CH-CHILD
           IF CH-CHILD = 0
              MOVE 1 TO CH-FAIL
              MOVE "invalid saved file length" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-INT" USING CH-CHILD CH-VAL CH-OK
           IF CH-OK NOT = 1 OR CH-VAL < 0
              MOVE 1 TO CH-FAIL
              MOVE "invalid saved file length" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE CH-VAL TO CH-TMP-LEN
           MOVE "mode" TO CH-KEY
           MOVE 4 TO CH-KEYLEN
           CALL "JSON-FIND" USING CH-NODE CH-KEY CH-KEYLEN CH-CHILD
           IF CH-CHILD = 0
              MOVE 1 TO CH-FAIL
              MOVE "invalid saved file mode" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           CALL "JSON-GET-INT" USING CH-CHILD CH-VAL CH-OK
           IF CH-OK NOT = 1 OR CH-VAL < 0
              MOVE 1 TO CH-FAIL
              MOVE "invalid saved file mode" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE CH-VAL TO CH-TMP-MODE
           MOVE 0 TO CH-BLOB-STORED
           MOVE "blob" TO CH-KEY
           MOVE 4 TO CH-KEYLEN
           CALL "JSON-FIND" USING CH-NODE CH-KEY CH-KEYLEN CH-CHILD
           IF CH-CHILD > 0
              CALL "JSON-TYPE" USING CH-CHILD CH-TYPE
              IF CH-TYPE NOT = 3
                 MOVE 1 TO CH-FAIL
                 MOVE "invalid saved file blob" TO CH-ERR
                 EXIT PARAGRAPH
              END-IF
              MOVE SPACES TO CH-JERR
              CALL "JSON-GET-STRING" USING CH-CHILD CH-TMP-SHA
                64 CH-STRLEN CH-JERR
              IF CH-JERR NOT = SPACES OR CH-STRLEN NOT = 64
                 MOVE 1 TO CH-FAIL
                 MOVE "invalid saved file blob" TO CH-ERR
                 EXIT PARAGRAPH
              END-IF
              PERFORM CH-VALIDATE-HEX64
              IF CH-VALID-FLAG NOT = 1
                 MOVE 1 TO CH-FAIL
                 MOVE "invalid saved file blob" TO CH-ERR
                 EXIT PARAGRAPH
              END-IF
              MOVE 1 TO CH-BLOB-STORED
           END-IF
           EXIT.

       CH-VALIDATE-HEX64.
           MOVE 1 TO CH-VALID-FLAG
           PERFORM VARYING CH-HEX-I FROM 1 BY 1 UNTIL CH-HEX-I > 64
              MOVE CH-TMP-SHA(CH-HEX-I:1) TO CH-HEX-CH
              IF CH-HEX-CH NOT >= "0" OR CH-HEX-CH NOT <= "9"
                 IF CH-HEX-CH NOT >= "a" OR CH-HEX-CH NOT <= "f"
                    MOVE 0 TO CH-VALID-FLAG
                    EXIT PERFORM
                 END-IF
              END-IF
           END-PERFORM
           EXIT.

       CH-MERGE-UNDO-CHANGE.
           MOVE 0 TO CH-DIFF-FOUND
           PERFORM VARYING CH-J FROM 1 BY 1
              UNTIL CH-J > CH-CHANGE-COUNT OR CH-DIFF-FOUND = 1
              IF CH-CH-PATH(CH-J)(1:CH-CH-LEN(CH-J)) =
                 CH-PATH(1:CH-PATHLEN)
                 MOVE 1 TO CH-DIFF-FOUND
                 MOVE 0 TO CH-VALID-FLAG
                 IF CH-CH-A-EXISTS(CH-J) NOT = CH-UB-EXISTS
                    MOVE 1 TO CH-VALID-FLAG
                 ELSE
                    IF CH-CH-A-EXISTS(CH-J) = 1
                       IF CH-CH-A-SIZE(CH-J) NOT = CH-UB-LEN OR
                          CH-CH-A-MODE(CH-J) NOT = CH-UB-MODE OR
                          CH-CH-A-SHA(CH-J) NOT = CH-UB-SHA
                          MOVE 1 TO CH-VALID-FLAG
                       END-IF
                    END-IF
                 END-IF
                 IF CH-VALID-FLAG = 1 AND CH-UNDO-DOUBT = 0
                    MOVE 1 TO CH-UNDO-DOUBT
                    MOVE 0 TO CH-UNDO-DOUBT-RECORDED
                    MOVE SPACES TO CH-UNDO-DOUBT-MSG
                    MOVE "a file was modified between two commands"
                      TO CH-UNDO-DOUBT-MSG
                    MOVE " that changed it"
                      TO CH-UNDO-DOUBT-MSG(41:16)
                 END-IF
                 IF CH-UA-EXISTS = 1
                    MOVE CH-UA-LEN TO CH-CH-A-SIZE(CH-J)
                    MOVE CH-UA-MODE TO CH-CH-A-MODE(CH-J)
                    MOVE CH-UA-SHA TO CH-CH-A-SHA(CH-J)
                    MOVE 1 TO CH-CH-A-EXISTS(CH-J)
                    MOVE CH-UA-BLOB TO CH-CH-A-BLOB(CH-J)
                 ELSE
                    MOVE 0 TO CH-CH-A-EXISTS(CH-J)
                 END-IF
              END-IF
           END-PERFORM
           IF CH-DIFF-FOUND = 1
              EXIT PARAGRAPH
           END-IF
           IF CH-CHANGE-COUNT >= CH-MAX-FILES
              MOVE 1 TO CH-FAIL
              MOVE "resource_limit: too many changed files" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           ADD 1 TO CH-CHANGE-COUNT
           MOVE CH-PATHLEN TO CH-CH-LEN(CH-CHANGE-COUNT)
           MOVE SPACES TO CH-CH-PATH(CH-CHANGE-COUNT)
           IF CH-PATHLEN > 0
              MOVE CH-PATH(1:CH-PATHLEN)
                TO CH-CH-PATH(CH-CHANGE-COUNT)(1:CH-PATHLEN)
           END-IF
           MOVE 0 TO CH-CH-B-EXISTS(CH-CHANGE-COUNT)
           MOVE 0 TO CH-CH-A-EXISTS(CH-CHANGE-COUNT)
           MOVE 0 TO CH-CH-B-BLOB(CH-CHANGE-COUNT)
           MOVE 0 TO CH-CH-A-BLOB(CH-CHANGE-COUNT)
           IF CH-UB-EXISTS = 1
              MOVE 1 TO CH-CH-B-EXISTS(CH-CHANGE-COUNT)
              MOVE CH-UB-LEN TO CH-CH-B-SIZE(CH-CHANGE-COUNT)
              MOVE CH-UB-MODE TO CH-CH-B-MODE(CH-CHANGE-COUNT)
              MOVE CH-UB-SHA TO CH-CH-B-SHA(CH-CHANGE-COUNT)
              MOVE CH-UB-BLOB TO CH-CH-B-BLOB(CH-CHANGE-COUNT)
           END-IF
           IF CH-UA-EXISTS = 1
              MOVE 1 TO CH-CH-A-EXISTS(CH-CHANGE-COUNT)
              MOVE CH-UA-LEN TO CH-CH-A-SIZE(CH-CHANGE-COUNT)
              MOVE CH-UA-MODE TO CH-CH-A-MODE(CH-CHANGE-COUNT)
              MOVE CH-UA-SHA TO CH-CH-A-SHA(CH-CHANGE-COUNT)
              MOVE CH-UA-BLOB TO CH-CH-A-BLOB(CH-CHANGE-COUNT)
           END-IF
           EXIT.

       CH-VALIDATE-UNDO-PATH.
           MOVE 0 TO CH-PATH-ROOT-FOUND
           IF CH-PATHLEN < 1 OR CH-PATH(1:1) NOT = "/"
              MOVE 1 TO CH-FAIL
              MOVE "invalid change path in journal" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           IF CH-PATHLEN > 1 AND
              CH-PATH(CH-PATHLEN:1) = "/"
              MOVE 1 TO CH-FAIL
              MOVE "invalid change path in journal" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           PERFORM CH-PATH-HAS-DOTDOT
           IF CH-VALID-FLAG = 1
              MOVE 1 TO CH-FAIL
              MOVE "invalid change path in journal" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           PERFORM CH-PATH-HAS-GIT
           IF CH-VALID-FLAG = 1
              MOVE 1 TO CH-FAIL
              MOVE "invalid change path in journal" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE 2 TO CH-UP-I
           PERFORM UNTIL CH-UP-I > CH-PATHLEN
              IF CH-PATH(CH-UP-I:1) = "/" AND
                 CH-PATH(CH-UP-I - 1:1) = "/"
                 MOVE 1 TO CH-FAIL
                 MOVE "invalid change path in journal" TO CH-ERR
                 EXIT PARAGRAPH
              END-IF
              ADD 1 TO CH-UP-I
           END-PERFORM
           CALL "SANDBOX-PATH-HIDDEN" USING CH-PATH CH-PATHLEN
             CH-HIDDEN
           IF CH-HIDDEN = 1
              MOVE 1 TO CH-FAIL
              MOVE "invalid change path in journal" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING CH-UP-J FROM 1 BY 1
              UNTIL CH-UP-J > CH-WRITES-COUNT OR
              CH-PATH-ROOT-FOUND = 1
              IF CH-WR-LEN(CH-UP-J) = 1 AND
                 CH-WR-PATH(CH-UP-J)(1:1) = "/"
                 MOVE 1 TO CH-PATH-ROOT-FOUND
              ELSE
                 IF CH-PATHLEN = CH-WR-LEN(CH-UP-J) AND
                    CH-PATH(1:CH-PATHLEN) =
                    CH-WR-PATH(CH-UP-J)(1:CH-WR-LEN(CH-UP-J))
                    MOVE 1 TO CH-PATH-ROOT-FOUND
                 ELSE
                    IF CH-PATHLEN > CH-WR-LEN(CH-UP-J) AND
                       CH-PATH(1:CH-WR-LEN(CH-UP-J)) =
                       CH-WR-PATH(CH-UP-J)(1:CH-WR-LEN(CH-UP-J))
                       IF CH-PATH(CH-WR-LEN(CH-UP-J) + 1:1) = "/"
                          MOVE 1 TO CH-PATH-ROOT-FOUND
                       END-IF
                    END-IF
                 END-IF
              END-IF
           END-PERFORM
           IF CH-PATH-ROOT-FOUND = 0
              MOVE 1 TO CH-FAIL
              MOVE "change path is outside recorded writable roots"
                TO CH-ERR
           END-IF
           EXIT.

       CH-PATH-HAS-GIT.
           MOVE 0 TO CH-VALID-FLAG
           MOVE 1 TO CH-UP-I
           PERFORM UNTIL CH-UP-I > CH-PATHLEN
              IF CH-PATH(CH-UP-I:1) = "/"
                 ADD 1 TO CH-UP-I
              ELSE
                 MOVE CH-UP-I TO CH-UP-J
                 PERFORM UNTIL CH-UP-I > CH-PATHLEN OR
                    CH-PATH(CH-UP-I:1) = "/"
                    ADD 1 TO CH-UP-I
                 END-PERFORM
                 COMPUTE CH-UP-K = CH-UP-I - CH-UP-J
                 IF CH-UP-K >= 4
                    MOVE CH-PATH(CH-UP-J:CH-UP-K) TO CH-STR
                    MOVE CH-UP-K TO CH-STRLEN
                    MOVE FUNCTION LOWER-CASE(CH-STR(1:CH-STRLEN))
                      TO CH-STR(1:CH-STRLEN)
                    IF CH-STR(CH-STRLEN - 3:4) = ".git"
                       MOVE 1 TO CH-VALID-FLAG
                       EXIT PARAGRAPH
                    END-IF
                 END-IF
              END-IF
           END-PERFORM
           EXIT.

       CH-PATH-HAS-DOTDOT.
           MOVE 0 TO CH-VALID-FLAG
           MOVE 1 TO CH-UP-I
           PERFORM UNTIL CH-UP-I > CH-PATHLEN
              IF CH-PATH(CH-UP-I:1) = "/"
                 ADD 1 TO CH-UP-I
              ELSE
                 MOVE CH-UP-I TO CH-UP-J
                 PERFORM UNTIL CH-UP-I > CH-PATHLEN OR
                    CH-PATH(CH-UP-I:1) = "/"
                    ADD 1 TO CH-UP-I
                 END-PERFORM
                 COMPUTE CH-UP-K = CH-UP-I - CH-UP-J
                 IF CH-UP-K = 1 OR CH-UP-K = 2
                    IF CH-PATH(CH-UP-J:CH-UP-K) = "." OR
                       CH-PATH(CH-UP-J:CH-UP-K) = ".."
                       MOVE 1 TO CH-VALID-FLAG
                       EXIT PARAGRAPH
                    END-IF
                 END-IF
              END-IF
           END-PERFORM
           EXIT.

       CH-UNDO-PREFLIGHT.
           MOVE 0 TO CH-UNDO-ANY
           PERFORM VARYING CH-I FROM 1 BY 1
              UNTIL CH-I > CH-CHANGE-COUNT OR CH-FAIL = 1
              MOVE CH-CH-PATH(CH-I) TO CH-PATH
              MOVE CH-CH-LEN(CH-I) TO CH-PATHLEN
              PERFORM CH-VALIDATE-UNDO-PATH
              IF CH-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
              PERFORM CH-META-FILE
              IF CH-FAIL = 1
                 EXIT PARAGRAPH
              END-IF
              IF CH-META-KIND = 2
                 MOVE 1 TO CH-FAIL
                 MOVE SPACES TO CH-ERR
                 STRING "a directory now occupies the changed path "
                   CH-PATH(1:CH-PATHLEN) DELIMITED BY SIZE
                   INTO CH-ERR
                 END-STRING
                 EXIT PARAGRAPH
              END-IF
              PERFORM CH-CURRENT-MATCHES
              IF CH-MATCH-BEFORE = 1
                 MOVE 0 TO CH-NR(CH-I)
                 MOVE 0 TO CH-ND(CH-I)
                 MOVE 1 TO CH-AB(CH-I)
              ELSE
                 IF CH-MATCH-AFTER-FLAG = 1
                    MOVE 0 TO CH-AB(CH-I)
                    IF CH-CH-B-EXISTS(CH-I) = 1
                       MOVE 1 TO CH-NR(CH-I)
                       MOVE 0 TO CH-ND(CH-I)
                       PERFORM CH-VERIFY-BEFORE-BLOB
                       IF CH-FAIL = 1
                          EXIT PARAGRAPH
                       END-IF
                    ELSE
                       MOVE 0 TO CH-NR(CH-I)
                       MOVE 1 TO CH-ND(CH-I)
                    END-IF
                    MOVE 1 TO CH-UNDO-ANY
                 ELSE
                    MOVE 1 TO CH-FAIL
                    MOVE SPACES TO CH-ERR
                    STRING "undo is not possible, because these files "
                      "have been modified since: "
                      CH-PATH(1:CH-PATHLEN) DELIMITED BY SIZE
                      INTO CH-ERR
                    END-STRING
                    EXIT PARAGRAPH
                 END-IF
              END-IF
           END-PERFORM
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF CH-UNDO-DOUBT = 1 AND CH-UNDO-ANY = 1
              MOVE 1 TO CH-FAIL
              MOVE SPACES TO CH-ERR
              STRING "undo is not possible: "
                FUNCTION TRIM(CH-UNDO-DOUBT-MSG)
                DELIMITED BY SIZE INTO CH-ERR
              END-STRING
           END-IF
           EXIT.

       CH-CURRENT-MATCHES.
           MOVE 0 TO CH-MATCH-BEFORE CH-MATCH-AFTER-FLAG
           IF CH-CH-B-EXISTS(CH-I) = 1
              IF CH-META-EXISTS = 1 AND
                 CH-META-LEN = CH-CH-B-SIZE(CH-I) AND
                 CH-META-MODE = CH-CH-B-MODE(CH-I) AND
                 CH-META-SHA = CH-CH-B-SHA(CH-I)
                 MOVE 1 TO CH-MATCH-BEFORE
              END-IF
           ELSE
              IF CH-META-EXISTS = 0
                 MOVE 1 TO CH-MATCH-BEFORE
              END-IF
           END-IF
           IF CH-CH-A-EXISTS(CH-I) = 1
              IF CH-META-EXISTS = 1 AND
                 CH-META-LEN = CH-CH-A-SIZE(CH-I) AND
                 CH-META-MODE = CH-CH-A-MODE(CH-I) AND
                 CH-META-SHA = CH-CH-A-SHA(CH-I)
                 MOVE 1 TO CH-MATCH-AFTER-FLAG
              END-IF
           ELSE
              IF CH-META-EXISTS = 0
                 MOVE 1 TO CH-MATCH-AFTER-FLAG
              END-IF
           END-IF
           EXIT.

       CH-VERIFY-BEFORE-BLOB.
           IF CH-CH-B-BLOB(CH-I) NOT = 1
              MOVE 1 TO CH-FAIL
              MOVE SPACES TO CH-ERR
              STRING "the earlier content of " CH-PATH(1:CH-PATHLEN)
                " was not stored" DELIMITED BY SIZE INTO CH-ERR
              END-STRING
              EXIT PARAGRAPH
           END-IF
           MOVE CH-CH-B-SHA(CH-I) TO CH-META-SHA
           MOVE CH-CH-B-SIZE(CH-I) TO CH-META-LEN
           PERFORM CH-BLOB-PATHS
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM CH-VERIFY-BLOB
           EXIT.

       CH-UNDO-APPLY.
           PERFORM VARYING CH-I FROM 1 BY 1
              UNTIL CH-I > CH-CHANGE-COUNT OR CH-FAIL = 1
              IF CH-ND(CH-I) = 1
                 MOVE CH-CH-PATH(CH-I) TO CH-PATH
                 MOVE CH-CH-LEN(CH-I) TO CH-PATHLEN
                 PERFORM CH-META-FILE
                 IF CH-FAIL = 1
                    EXIT PARAGRAPH
                 END-IF
                 IF CH-META-EXISTS NOT = 1 OR
                    CH-CH-A-EXISTS(CH-I) NOT = 1 OR
                    CH-META-LEN NOT = CH-CH-A-SIZE(CH-I) OR
                    CH-META-MODE NOT = CH-CH-A-MODE(CH-I) OR
                    CH-META-SHA NOT = CH-CH-A-SHA(CH-I)
                    MOVE 1 TO CH-FAIL
                    MOVE "a file was modified while undo was running"
                      TO CH-ERR
                    EXIT PARAGRAPH
                 END-IF
                 CALL "sp_remove_path_safe" USING CH-PATH CH-PATHLEN
                   RETURNING CH-RC
                 IF CH-RC NOT = 0
                    MOVE 1 TO CH-FAIL
                    MOVE "undo could not remove a changed file"
                      TO CH-ERR
                    EXIT PARAGRAPH
                 END-IF
                 MOVE CH-CH-PATH(CH-I) TO CH-ESC-SRC
                 MOVE CH-CH-LEN(CH-I) TO CH-ESC-SRCLEN
                 MOVE "removed: " TO CH-UNDO-PREFIX
                 MOVE 9 TO CH-UNDO-PREFIXLEN
                 PERFORM CH-UNDO-APPEND-MSG
                 IF CH-FAIL = 1
                    EXIT PARAGRAPH
                 END-IF
              END-IF
           END-PERFORM
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           PERFORM VARYING CH-I FROM 1 BY 1
              UNTIL CH-I > CH-CHANGE-COUNT OR CH-FAIL = 1
              IF CH-NR(CH-I) = 1
                 MOVE CH-CH-PATH(CH-I) TO CH-PATH
                 MOVE CH-CH-LEN(CH-I) TO CH-PATHLEN
                 PERFORM CH-RESTORE-ONE
              ELSE
                 IF CH-AB(CH-I) = 1
                    MOVE CH-CH-PATH(CH-I) TO CH-ESC-SRC
                    MOVE CH-CH-LEN(CH-I) TO CH-ESC-SRCLEN
                    MOVE "already in previous state: "
                      TO CH-UNDO-PREFIX
                    MOVE 27 TO CH-UNDO-PREFIXLEN
                    PERFORM CH-UNDO-APPEND-MSG
                    IF CH-FAIL = 1
                       EXIT PARAGRAPH
                    END-IF
                 END-IF
              END-IF
           END-PERFORM
           EXIT.

       CH-RESTORE-ONE.
           PERFORM CH-META-FILE
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF CH-CH-A-EXISTS(CH-I) = 1
              IF CH-META-EXISTS NOT = 1 OR
                 CH-META-LEN NOT = CH-CH-A-SIZE(CH-I) OR
                 CH-META-MODE NOT = CH-CH-A-MODE(CH-I) OR
                 CH-META-SHA NOT = CH-CH-A-SHA(CH-I)
                 MOVE 1 TO CH-FAIL
                 MOVE "a file was modified while undo was running"
                   TO CH-ERR
                 EXIT PARAGRAPH
              END-IF
           ELSE
              IF CH-META-EXISTS = 1
                 MOVE 1 TO CH-FAIL
                 MOVE "a file was created while undo was running"
                   TO CH-ERR
                 EXIT PARAGRAPH
              END-IF
           END-IF
           MOVE CH-CH-B-SHA(CH-I) TO CH-META-SHA
           MOVE CH-CH-B-SIZE(CH-I) TO CH-META-LEN
           MOVE CH-CH-B-BLOB(CH-I) TO CH-BLOB-STORED
           PERFORM CH-BLOB-PATHS
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE CH-BUFMAX TO CH-BUFLEN
           CALL "sp_read_plain_file" USING CH-BLOB-PATH
             CH-BLOB-PATHLEN CH-BUF CH-BUFMAX CH-BUFLEN CH-IS-PLAIN
             RETURNING CH-RC
           IF CH-RC NOT = 0 OR CH-IS-PLAIN NOT = 1 OR
              CH-BUFLEN NOT = CH-CH-B-SIZE(CH-I)
              MOVE 1 TO CH-FAIL
              MOVE "cannot read stored earlier content" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           CALL "sp_sha256" USING CH-EMPTY CH-ZERO CH-BUF
             CH-BUFLEN CH-SHA-OUT
           IF CH-SHA-OUT NOT = CH-CH-B-SHA(CH-I)
              MOVE 1 TO CH-FAIL
              MOVE "stored earlier content hash mismatch" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE CH-CH-B-MODE(CH-I) TO CH-TMP-MODE
           CALL "sp_write_temp_rename" USING CH-CH-PATH(CH-I)
             CH-CH-LEN(CH-I) CH-BUF CH-BUFLEN CH-TMP-MODE
             RETURNING CH-RC
           IF CH-RC NOT = 0
              MOVE 1 TO CH-FAIL
              MOVE "undo could not restore a changed file" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE CH-CH-PATH(CH-I) TO CH-ESC-SRC
           MOVE CH-CH-LEN(CH-I) TO CH-ESC-SRCLEN
           MOVE "restored: " TO CH-UNDO-PREFIX
           MOVE 10 TO CH-UNDO-PREFIXLEN
           PERFORM CH-UNDO-APPEND-MSG
           EXIT.

       CH-UNDO-APPEND-MSG.
           IF CH-RESULT-PTR + CH-ESC-SRCLEN +
              CH-UNDO-PREFIXLEN + 4 > 1048576
              MOVE 1 TO CH-FAIL
              MOVE "resource_limit: undo result too large" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           IF CH-RESULT-PTR > 1
              MOVE X"0A" TO L-RESULT(CH-RESULT-PTR:1)
              ADD 1 TO CH-RESULT-PTR
           END-IF
           IF CH-UNDO-PREFIXLEN > 0
              MOVE CH-UNDO-PREFIX(1:CH-UNDO-PREFIXLEN)
                TO L-RESULT(CH-RESULT-PTR:CH-UNDO-PREFIXLEN)
              ADD CH-UNDO-PREFIXLEN TO CH-RESULT-PTR
           END-IF
           IF CH-ESC-SRCLEN > 0
              MOVE CH-ESC-SRC(1:CH-ESC-SRCLEN)
                TO L-RESULT(CH-RESULT-PTR:CH-ESC-SRCLEN)
              ADD CH-ESC-SRCLEN TO CH-RESULT-PTR
           END-IF
           EXIT.

       CH-BUILD-UNDONE-JSON.
           MOVE SPACES TO CH-JSON
           MOVE 1 TO CH-JSONPTR
           MOVE '{"kind":"undone","files":[' TO CH-LIT
           PERFORM CH-APPEND-LIT
           PERFORM VARYING CH-I FROM 1 BY 1
              UNTIL CH-I > CH-CHANGE-COUNT OR CH-FAIL = 1
              IF CH-I > 1
                 MOVE "," TO CH-LIT
                 PERFORM CH-APPEND-LIT
              END-IF
              MOVE CH-CH-PATH(CH-I) TO CH-ESC-SRC
              MOVE CH-CH-LEN(CH-I) TO CH-ESC-SRCLEN
              PERFORM CH-APPEND-ESCAPED
           END-PERFORM
           MOVE '],"asked":' TO CH-LIT
           PERFORM CH-APPEND-LIT
           MOVE CH-ASKED TO CH-ESC-SRC
           MOVE CH-ASKEDLEN TO CH-ESC-SRCLEN
           PERFORM CH-APPEND-ESCAPED
           MOVE ',"commands":[' TO CH-LIT
           PERFORM CH-APPEND-LIT
           PERFORM VARYING CH-I FROM 1 BY 1
              UNTIL CH-I > CH-COMMAND-COUNT OR CH-FAIL = 1
              IF CH-I > 1
                 MOVE "," TO CH-LIT
                 PERFORM CH-APPEND-LIT
              END-IF
              MOVE CH-CMD-ID(CH-I) TO CH-ESC-SRC
              MOVE CH-CMD-IDLEN(CH-I) TO CH-ESC-SRCLEN
              PERFORM CH-APPEND-ESCAPED
           END-PERFORM
           MOVE "]}" TO CH-LIT
           PERFORM CH-APPEND-LIT
           IF CH-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           COMPUTE CH-JSONLEN = CH-JSONPTR - 1
           EXIT.

       CH-LOAD-RECORD.
           MOVE SPACES TO CH-REC-ERR
           MOVE 0 TO CH-REC-PAYLOADLEN
           CALL "JOURNAL-RECORD-PAYLOAD" USING CH-REC-I
             CH-REC-PAYLOAD 4194304 CH-REC-PAYLOADLEN CH-REC-ERR
           IF CH-REC-ERR NOT = SPACES
              MOVE 1 TO CH-FAIL
              MOVE "cannot read journal record" TO CH-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE SPACES TO CH-JERR
           CALL "JSON-PARSE" USING CH-REC-PAYLOAD CH-REC-PAYLOADLEN
             CH-ROOT CH-JERR CH-JERRPOS
           IF CH-ROOT = 0
              MOVE 1 TO CH-FAIL
              MOVE "cannot parse journal record" TO CH-ERR
           END-IF
           EXIT.

       END PROGRAM CHANGES.
