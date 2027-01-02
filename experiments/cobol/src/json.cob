       IDENTIFICATION DIVISION.
       PROGRAM-ID. JSON.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 J-SRC-CAP PIC S9(9) COMP-5 VALUE 4194304.
       01 J-SRC PIC X(4194304).
       01 J-POS PIC S9(9) COMP-5.
       01 J-LEN PIC S9(9) COMP-5.
       01 J-FAIL PIC S9(4) COMP-5.
       01 J-ERR PIC X(32).
       01 J-ERRPOS PIC S9(9) COMP-5.
       01 J-NODE-MAX PIC S9(9) COMP-5 VALUE 32768.
       01 J-NEXT-NODE PIC S9(9) COMP-5.
       01 J-ROOT-IDX PIC S9(9) COMP-5.
       01 J-NODES.
          05 JN OCCURS 32768.
             10 JN-TYPE PIC S9(4) COMP-5.
             10 JN-START PIC S9(9) COMP-5.
             10 JN-LEN PIC S9(9) COMP-5.
             10 JN-KSTART PIC S9(9) COMP-5.
             10 JN-KLEN PIC S9(9) COMP-5.
             10 JN-FIRST PIC S9(9) COMP-5.
             10 JN-LAST PIC S9(9) COMP-5.
             10 JN-NEXT PIC S9(9) COMP-5.
             10 JN-COUNT PIC S9(9) COMP-5.
       01 J-KEY-CAP PIC S9(9) COMP-5 VALUE 1048576.
       01 J-KEYS PIC X(1048576).
       01 J-KEY-USED PIC S9(9) COMP-5.
       01 J-DEPTH-MAX PIC S9(9) COMP-5 VALUE 256.
       01 J-DEPTH PIC S9(9) COMP-5.
       01 J-STACK.
          05 JS OCCURS 256.
             10 JS-NODE PIC S9(9) COMP-5.
             10 JS-TYPE PIC S9(4) COMP-5.
             10 JS-STATE PIC S9(4) COMP-5.
             10 JS-KSTART PIC S9(9) COMP-5.
             10 JS-KLEN PIC S9(9) COMP-5.
       01 J-TMP-IDX PIC S9(9) COMP-5.
       01 J-TMP-IDX2 PIC S9(9) COMP-5.
       01 J-TMP-PREV PIC S9(9) COMP-5.
       01 J-ALLOW-DUP PIC S9(4) COMP-5 VALUE 0.
       01 J-TMP-CH PIC X.
       01 J-TMP-ORD PIC S9(9) COMP-5.
       01 J-TMP-VAL PIC S9(9) COMP-5.
       01 J-TMP-VAL2 PIC S9(9) COMP-5.
       01 J-PARENT PIC S9(9) COMP-5.
       01 J-PKEY-START PIC S9(9) COMP-5.
       01 J-PKEY-LEN PIC S9(9) COMP-5.
       01 J-PUSHED PIC S9(4) COMP-5.
       01 J-RAW-START PIC S9(9) COMP-5.
       01 J-RAW-LEN PIC S9(9) COMP-5.
       01 J-SCAN-POS PIC S9(9) COMP-5.
       01 J-CODEPOINT PIC S9(18) COMP-5.
       01 J-UNIT PIC S9(9) COMP-5.
       01 J-UNIT2 PIC S9(9) COMP-5.
       01 J-U-START PIC S9(9) COMP-5.
       01 J-U-LEN PIC S9(9) COMP-5.
       01 J-U-MODE PIC S9(4) COMP-5.
       01 J-U-MAX PIC S9(9) COMP-5.
       01 J-U-OUT PIC S9(9) COMP-5.
       01 J-U-IN PIC S9(9) COMP-5.
       01 J-U-END PIC S9(9) COMP-5.
       01 J-U-CH PIC X.
       01 J-U-ORD PIC S9(9) COMP-5.
       01 J-U-I PIC S9(9) COMP-5.
       01 J-U-B1 PIC S9(9) COMP-5.
       01 J-U-B2 PIC S9(9) COMP-5.
       01 J-U-B3 PIC S9(9) COMP-5.
       01 J-U-B4 PIC S9(9) COMP-5.
       01 J-INT-MAX PIC S9(18) COMP-5 VALUE 9223372036854775807.
       01 J-INT-ACC PIC S9(18) COMP-5.
       01 J-INT-NEG PIC S9(4) COMP-5.
       01 J-INT-DIGIT PIC S9(9) COMP-5.
       01 J-INT-OK PIC S9(4) COMP-5.
       01 J-NUM-I PIC S9(9) COMP-5.
       01 J-NUM-CH PIC X.
       01 J-NUM-ORD PIC S9(9) COMP-5.
       01 J-ESC-I PIC S9(9) COMP-5.
       01 J-ESC-ORD PIC S9(9) COMP-5.
       01 J-ESC-OUT PIC S9(9) COMP-5.
       01 J-ESC-LIMIT PIC S9(9) COMP-5.
       01 J-HEX-VAL PIC S9(9) COMP-5.
       01 J-HEX-OK PIC S9(4) COMP-5.
       01 J-HEX-POS PIC S9(9) COMP-5.
       01 J-HEX-CH PIC X.
       01 J-HEX-D PIC S9(9) COMP-5.
       01 J-UTF8-LO PIC S9(9) COMP-5.
       01 J-UTF8-HI PIC S9(9) COMP-5.
       01 J-U-BYTE PIC S9(9) COMP-5.
       LINKAGE SECTION.
       01 L-TEXT PIC X(4194304).
       01 L-LEN PIC S9(9) COMP-5.
       01 L-ROOT PIC S9(9) COMP-5.
       01 L-ERR PIC X(32).
       01 L-POS PIC S9(9) COMP-5.
       01 L-NODE PIC S9(9) COMP-5.
       01 L-KEY PIC X(256).
       01 L-KEYLEN PIC S9(9) COMP-5.
       01 L-OUT PIC X(1048576).
       01 L-OUTMAX PIC S9(9) COMP-5.
       01 L-OUTLEN PIC S9(9) COMP-5.
       01 L-VALUE PIC S9(18) COMP-5.
       01 L-OK PIC S9(9) COMP-5.
       01 L-INDEX PIC S9(9) COMP-5.
       01 L-CHILD PIC S9(9) COMP-5.
       01 L-COUNT PIC S9(9) COMP-5.
       PROCEDURE DIVISION.
       ENTRY "JSON-PARSE" USING L-TEXT L-LEN L-ROOT L-ERR L-POS.
           MOVE 0 TO J-ALLOW-DUP
           PERFORM P-PARSE-DOCUMENT
           GOBACK.

       ENTRY "JSON-PARSE-LAST" USING L-TEXT L-LEN L-ROOT L-ERR L-POS.
           MOVE 1 TO J-ALLOW-DUP
           PERFORM P-PARSE-DOCUMENT
           GOBACK.

       P-PARSE-DOCUMENT.
           MOVE 0 TO J-FAIL
           MOVE SPACES TO J-ERR
           MOVE 0 TO J-ERRPOS
           MOVE 0 TO L-ROOT
           MOVE 0 TO L-POS
           MOVE SPACES TO L-ERR
           IF L-LEN < 0 OR L-LEN > J-SRC-CAP
              MOVE "resource_limit" TO J-ERR
              MOVE 0 TO J-ERRPOS
              MOVE 1 TO J-FAIL
              MOVE J-ERR TO L-ERR
              MOVE 0 TO L-POS
              EXIT PARAGRAPH
           END-IF
           IF L-LEN > 0
              MOVE L-TEXT(1:L-LEN) TO J-SRC(1:L-LEN)
           END-IF
           MOVE L-LEN TO J-LEN
           MOVE 1 TO J-POS
           MOVE 0 TO J-NEXT-NODE
           MOVE 0 TO J-KEY-USED
           MOVE 0 TO J-DEPTH
           MOVE 0 TO J-ROOT-IDX
           PERFORM P-CLEAR-NODE0
           PERFORM P-SKIP-WS
           IF J-POS > J-LEN
              MOVE "empty" TO J-ERR
              MOVE J-POS TO J-ERRPOS
              MOVE 1 TO J-FAIL
           END-IF
           IF J-FAIL = 0
              MOVE 0 TO J-PARENT
              MOVE 0 TO J-PKEY-START
              MOVE 0 TO J-PKEY-LEN
              PERFORM P-PARSE-VALUE
           END-IF
           IF J-FAIL = 0 AND J-PUSHED = 0
              PERFORM P-SKIP-WS
              IF J-POS <= J-LEN
                 MOVE "trailing" TO J-ERR
                 MOVE J-POS TO J-ERRPOS
                 MOVE 1 TO J-FAIL
              END-IF
           END-IF
           IF J-FAIL = 0 AND J-DEPTH > 0
              PERFORM UNTIL J-DEPTH = 0 OR J-FAIL = 1
                 PERFORM P-CONTAINER-STEP
              END-PERFORM
           END-IF
           IF J-FAIL = 0 AND J-DEPTH = 0
              PERFORM P-SKIP-WS
              IF J-POS <= J-LEN
                 MOVE "trailing" TO J-ERR
                 MOVE J-POS TO J-ERRPOS
                 MOVE 1 TO J-FAIL
              END-IF
           END-IF
           IF J-FAIL = 1
              MOVE 0 TO L-ROOT
              MOVE J-ERR TO L-ERR
              MOVE J-ERRPOS TO L-POS
           ELSE
              MOVE J-ROOT-IDX TO L-ROOT
              MOVE 0 TO L-POS
           END-IF
           EXIT PARAGRAPH.

       ENTRY "JSON-TYPE" USING L-NODE L-OK.
           IF L-NODE >= 1 AND L-NODE <= J-NEXT-NODE
              MOVE JN-TYPE(L-NODE) TO L-OK
           ELSE
              MOVE 0 TO L-OK
           END-IF
           GOBACK.

       ENTRY "JSON-FIND" USING L-NODE L-KEY L-KEYLEN L-CHILD.
           MOVE 0 TO L-CHILD
           IF L-NODE < 1 OR L-NODE > J-NEXT-NODE
              GOBACK
           END-IF
           IF JN-TYPE(L-NODE) NOT = 1
              GOBACK
           END-IF
           MOVE JN-FIRST(L-NODE) TO J-TMP-IDX
           PERFORM UNTIL J-TMP-IDX = 0
              IF JN-KLEN(J-TMP-IDX) = L-KEYLEN
                 IF L-KEYLEN > 0
                    IF J-KEYS(JN-KSTART(J-TMP-IDX):
                         JN-KLEN(J-TMP-IDX)) = L-KEY(1:L-KEYLEN)
                       MOVE J-TMP-IDX TO L-CHILD
                       EXIT PERFORM
                    END-IF
                 ELSE
                    MOVE J-TMP-IDX TO L-CHILD
                    EXIT PERFORM
                 END-IF
              END-IF
              MOVE JN-NEXT(J-TMP-IDX) TO J-TMP-IDX
           END-PERFORM
           GOBACK.

       ENTRY "JSON-GET-STRING" USING L-NODE L-OUT L-OUTMAX L-OUTLEN
             L-ERR.
           MOVE 0 TO L-OUTLEN
           MOVE SPACES TO L-ERR
           IF L-NODE < 1 OR L-NODE > J-NEXT-NODE
              MOVE "invalid_node" TO L-ERR
              GOBACK
           END-IF
           IF JN-TYPE(L-NODE) NOT = 3
              MOVE "not_string" TO L-ERR
              GOBACK
           END-IF
           MOVE JN-START(L-NODE) TO J-U-START
           MOVE JN-LEN(L-NODE) TO J-U-LEN
           MOVE 2 TO J-U-MODE
           MOVE L-OUTMAX TO J-U-MAX
           MOVE 0 TO J-U-OUT
           MOVE 0 TO J-FAIL
           MOVE SPACES TO J-ERR
           PERFORM P-UNESCAPE
           IF J-FAIL = 1
              MOVE J-ERR TO L-ERR
              MOVE 0 TO L-OUTLEN
           ELSE
              MOVE J-U-OUT TO L-OUTLEN
           END-IF
           GOBACK.

       ENTRY "JSON-GET-KEY" USING L-NODE L-OUT L-OUTMAX L-OUTLEN
             L-ERR.
           MOVE 0 TO L-OUTLEN
           MOVE SPACES TO L-ERR
           IF L-NODE < 1 OR L-NODE > J-NEXT-NODE
              MOVE "invalid_node" TO L-ERR
              GOBACK
           END-IF
           IF JN-KLEN(L-NODE) > L-OUTMAX
              MOVE "string_too_long" TO L-ERR
              GOBACK
           END-IF
           IF JN-KLEN(L-NODE) > 0
              MOVE J-KEYS(JN-KSTART(L-NODE):JN-KLEN(L-NODE))
                TO L-OUT(1:JN-KLEN(L-NODE))
           END-IF
           MOVE JN-KLEN(L-NODE) TO L-OUTLEN
           GOBACK.

       ENTRY "JSON-RAW" USING L-NODE L-OUT L-OUTMAX L-OUTLEN
             L-ERR.
           MOVE 0 TO L-OUTLEN
           MOVE SPACES TO L-ERR
           IF L-NODE < 1 OR L-NODE > J-NEXT-NODE
              MOVE "invalid_node" TO L-ERR
              GOBACK
           END-IF
           IF JN-LEN(L-NODE) > L-OUTMAX
              MOVE "string_too_long" TO L-ERR
              GOBACK
           END-IF
           IF JN-LEN(L-NODE) > 0
              MOVE J-SRC(JN-START(L-NODE):JN-LEN(L-NODE))
                TO L-OUT(1:JN-LEN(L-NODE))
           END-IF
           MOVE JN-LEN(L-NODE) TO L-OUTLEN
           GOBACK.

       ENTRY "JSON-GET-INT" USING L-NODE L-VALUE L-OK.
           MOVE 0 TO L-VALUE
           MOVE 0 TO L-OK
           IF L-NODE < 1 OR L-NODE > J-NEXT-NODE
              GOBACK
           END-IF
           IF JN-TYPE(L-NODE) NOT = 4
              GOBACK
           END-IF
           MOVE JN-START(L-NODE) TO J-RAW-START
           MOVE JN-LEN(L-NODE) TO J-RAW-LEN
           PERFORM P-PARSE-INT-RAW
           IF J-INT-OK = 1
              MOVE J-INT-ACC TO L-VALUE
              MOVE 1 TO L-OK
           END-IF
           GOBACK.

       ENTRY "JSON-GET-BOOL" USING L-NODE L-VALUE L-OK.
           MOVE 0 TO L-VALUE
           MOVE 0 TO L-OK
           IF L-NODE < 1 OR L-NODE > J-NEXT-NODE
              GOBACK
           END-IF
           EVALUATE JN-TYPE(L-NODE)
              WHEN 5
                 MOVE 1 TO L-VALUE
                 MOVE 1 TO L-OK
              WHEN 6
                 MOVE 0 TO L-VALUE
                 MOVE 1 TO L-OK
           END-EVALUATE
           GOBACK.

       ENTRY "JSON-ARRAY-COUNT" USING L-NODE L-COUNT.
           MOVE 0 TO L-COUNT
           IF L-NODE >= 1 AND L-NODE <= J-NEXT-NODE
              IF JN-TYPE(L-NODE) = 2
                 MOVE JN-COUNT(L-NODE) TO L-COUNT
              END-IF
           END-IF
           GOBACK.

       ENTRY "JSON-ARRAY-AT" USING L-NODE L-INDEX L-CHILD.
           MOVE 0 TO L-CHILD
           IF L-NODE < 1 OR L-NODE > J-NEXT-NODE
              GOBACK
           END-IF
           IF JN-TYPE(L-NODE) NOT = 2
              GOBACK
           END-IF
           IF L-INDEX < 1 OR L-INDEX > JN-COUNT(L-NODE)
              GOBACK
           END-IF
           MOVE JN-FIRST(L-NODE) TO J-TMP-IDX
           MOVE 1 TO J-TMP-IDX2
           PERFORM UNTIL J-TMP-IDX = 0 OR J-TMP-IDX2 = L-INDEX
              MOVE JN-NEXT(J-TMP-IDX) TO J-TMP-IDX
              ADD 1 TO J-TMP-IDX2
           END-PERFORM
           MOVE J-TMP-IDX TO L-CHILD
           GOBACK.

       ENTRY "JSON-OBJECT-COUNT" USING L-NODE L-COUNT.
           MOVE 0 TO L-COUNT
           IF L-NODE >= 1 AND L-NODE <= J-NEXT-NODE
              IF JN-TYPE(L-NODE) = 1
                 MOVE JN-COUNT(L-NODE) TO L-COUNT
              END-IF
           END-IF
           GOBACK.

       ENTRY "JSON-OBJECT-AT" USING L-NODE L-INDEX L-CHILD.
           MOVE 0 TO L-CHILD
           IF L-NODE < 1 OR L-NODE > J-NEXT-NODE
              GOBACK
           END-IF
           IF JN-TYPE(L-NODE) NOT = 1
              GOBACK
           END-IF
           IF L-INDEX < 1 OR L-INDEX > JN-COUNT(L-NODE)
              GOBACK
           END-IF
           MOVE JN-FIRST(L-NODE) TO J-TMP-IDX
           MOVE 1 TO J-TMP-IDX2
           PERFORM UNTIL J-TMP-IDX = 0 OR J-TMP-IDX2 = L-INDEX
              MOVE JN-NEXT(J-TMP-IDX) TO J-TMP-IDX
              ADD 1 TO J-TMP-IDX2
           END-PERFORM
           MOVE J-TMP-IDX TO L-CHILD
           GOBACK.

       ENTRY "JSON-ESCAPE" USING L-TEXT L-LEN L-OUT L-OUTMAX
             L-OUTLEN L-ERR.
           MOVE 0 TO L-OUTLEN
           MOVE SPACES TO L-ERR
           MOVE 0 TO J-FAIL
           MOVE SPACES TO J-ERR
           IF L-LEN < 0 OR L-LEN > 4194304
              MOVE "resource_limit" TO L-ERR
              GOBACK
           END-IF
           MOVE 0 TO J-ESC-OUT
           MOVE L-OUTMAX TO J-ESC-LIMIT
           MOVE 1 TO J-ESC-I
           PERFORM UNTIL J-ESC-I > L-LEN
              MOVE FUNCTION ORD(L-TEXT(J-ESC-I:1)) TO J-ESC-ORD
              SUBTRACT 1 FROM J-ESC-ORD
              EVALUATE J-ESC-ORD
                 WHEN 34
                    MOVE X"5C" TO J-TMP-CH
                    PERFORM P-ESC-APPEND
                    MOVE X"22" TO J-TMP-CH
                    PERFORM P-ESC-APPEND
                 WHEN 92
                    MOVE X"5C" TO J-TMP-CH
                    PERFORM P-ESC-APPEND
                    MOVE X"5C" TO J-TMP-CH
                    PERFORM P-ESC-APPEND
                 WHEN 8
                    MOVE X"5C" TO J-TMP-CH
                    PERFORM P-ESC-APPEND
                    MOVE "b" TO J-TMP-CH
                    PERFORM P-ESC-APPEND
                 WHEN 12
                    MOVE X"5C" TO J-TMP-CH
                    PERFORM P-ESC-APPEND
                    MOVE "f" TO J-TMP-CH
                    PERFORM P-ESC-APPEND
                 WHEN 10
                    MOVE X"5C" TO J-TMP-CH
                    PERFORM P-ESC-APPEND
                    MOVE "n" TO J-TMP-CH
                    PERFORM P-ESC-APPEND
                 WHEN 13
                    MOVE X"5C" TO J-TMP-CH
                    PERFORM P-ESC-APPEND
                    MOVE "r" TO J-TMP-CH
                    PERFORM P-ESC-APPEND
                 WHEN 9
                    MOVE X"5C" TO J-TMP-CH
                    PERFORM P-ESC-APPEND
                    MOVE "t" TO J-TMP-CH
                    PERFORM P-ESC-APPEND
                 WHEN OTHER
                    IF J-ESC-ORD < 32
                       MOVE X"5C" TO J-TMP-CH
                       PERFORM P-ESC-APPEND
                       MOVE "u" TO J-TMP-CH
                       PERFORM P-ESC-APPEND
                       MOVE "0" TO J-TMP-CH
                       PERFORM P-ESC-APPEND
                       MOVE "0" TO J-TMP-CH
                       PERFORM P-ESC-APPEND
                       DIVIDE J-ESC-ORD BY 16 GIVING J-HEX-VAL
                         REMAINDER J-HEX-D
                       PERFORM P-ESC-HEX
                       MOVE J-HEX-D TO J-HEX-VAL
                       PERFORM P-ESC-HEX
                    ELSE
                       MOVE L-TEXT(J-ESC-I:1) TO J-TMP-CH
                       PERFORM P-ESC-APPEND
                    END-IF
              END-EVALUATE
              IF J-FAIL = 1
                 MOVE J-ERR TO L-ERR
                 MOVE 0 TO L-OUTLEN
                 GOBACK
              END-IF
              ADD 1 TO J-ESC-I
           END-PERFORM
           MOVE J-ESC-OUT TO L-OUTLEN
           GOBACK.

       P-CLEAR-NODE0.
           MOVE 0 TO JN-TYPE(1) JN-START(1) JN-LEN(1) JN-KSTART(1)
           MOVE 0 TO JN-KLEN(1) JN-FIRST(1) JN-LAST(1) JN-NEXT(1)
           MOVE 0 TO JN-COUNT(1)
           EXIT.

       P-SKIP-WS.
           PERFORM UNTIL J-POS > J-LEN
              MOVE J-SRC(J-POS:1) TO J-TMP-CH
              IF J-TMP-CH = SPACE OR J-TMP-CH = X"09" OR
                 J-TMP-CH = X"0A" OR J-TMP-CH = X"0D"
                 ADD 1 TO J-POS
              ELSE
                 EXIT PERFORM
              END-IF
           END-PERFORM
           EXIT.

       P-SET-ERR.
           MOVE 1 TO J-FAIL
           MOVE J-POS TO J-ERRPOS
           EXIT.

       P-NEW-NODE.
           ADD 1 TO J-NEXT-NODE
           IF J-NEXT-NODE > J-NODE-MAX
              MOVE "node_limit" TO J-ERR
              PERFORM P-SET-ERR
              SUBTRACT 1 FROM J-NEXT-NODE
              MOVE 0 TO J-TMP-IDX
              EXIT
           END-IF
           MOVE J-NEXT-NODE TO J-TMP-IDX
           MOVE 0 TO JN-TYPE(J-NEXT-NODE)
           MOVE 0 TO JN-START(J-NEXT-NODE)
           MOVE 0 TO JN-LEN(J-NEXT-NODE)
           MOVE 0 TO JN-KSTART(J-NEXT-NODE)
           MOVE 0 TO JN-KLEN(J-NEXT-NODE)
           MOVE 0 TO JN-FIRST(J-NEXT-NODE)
           MOVE 0 TO JN-LAST(J-NEXT-NODE)
           MOVE 0 TO JN-NEXT(J-NEXT-NODE)
           MOVE 0 TO JN-COUNT(J-NEXT-NODE)
           EXIT.

       P-ATTACH.
           IF J-PARENT = 0
              MOVE J-TMP-IDX TO J-ROOT-IDX
           ELSE
              IF JN-FIRST(J-PARENT) = 0
                 MOVE J-TMP-IDX TO JN-FIRST(J-PARENT)
              ELSE
                 MOVE J-TMP-IDX TO JN-NEXT(JN-LAST(J-PARENT))
              END-IF
              MOVE J-TMP-IDX TO JN-LAST(J-PARENT)
              ADD 1 TO JN-COUNT(J-PARENT)
              MOVE J-PKEY-START TO JN-KSTART(J-TMP-IDX)
              MOVE J-PKEY-LEN TO JN-KLEN(J-TMP-IDX)
           END-IF
           EXIT.

       P-PUSH.
           ADD 1 TO J-DEPTH
           IF J-DEPTH > J-DEPTH-MAX
              MOVE "depth_limit" TO J-ERR
              PERFORM P-SET-ERR
              SUBTRACT 1 FROM J-DEPTH
              EXIT
           END-IF
           MOVE J-TMP-IDX TO JS-NODE(J-DEPTH)
           MOVE JN-TYPE(J-TMP-IDX) TO JS-TYPE(J-DEPTH)
           MOVE 0 TO JS-STATE(J-DEPTH)
           MOVE 0 TO JS-KSTART(J-DEPTH)
           MOVE 0 TO JS-KLEN(J-DEPTH)
           EXIT.

       P-PARSE-VALUE.
           PERFORM P-SKIP-WS
           IF J-POS > J-LEN
              MOVE "unexpected_end" TO J-ERR
              PERFORM P-SET-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE J-SRC(J-POS:1) TO J-TMP-CH
           EVALUATE J-TMP-CH
              WHEN "{"
                 PERFORM P-NEW-NODE
                 IF J-FAIL = 1
                    EXIT PARAGRAPH
                 END-IF
                 MOVE 1 TO JN-TYPE(J-TMP-IDX)
                 MOVE J-POS TO JN-START(J-TMP-IDX)
                 PERFORM P-ATTACH
                 PERFORM P-PUSH
                 IF J-FAIL = 0
                    ADD 1 TO J-POS
                    MOVE 1 TO J-PUSHED
                 END-IF
              WHEN "["
                 PERFORM P-NEW-NODE
                 IF J-FAIL = 1
                    EXIT PARAGRAPH
                 END-IF
                 MOVE 2 TO JN-TYPE(J-TMP-IDX)
                 MOVE J-POS TO JN-START(J-TMP-IDX)
                 PERFORM P-ATTACH
                 PERFORM P-PUSH
                 IF J-FAIL = 0
                    ADD 1 TO J-POS
                    MOVE 1 TO J-PUSHED
                 END-IF
              WHEN X"22"
                 PERFORM P-SCAN-STRING
                 IF J-FAIL = 1
                    EXIT PARAGRAPH
                 END-IF
                 PERFORM P-NEW-NODE
                 IF J-FAIL = 1
                    EXIT PARAGRAPH
                 END-IF
                 MOVE 3 TO JN-TYPE(J-TMP-IDX)
                 MOVE J-RAW-START TO JN-START(J-TMP-IDX)
                 MOVE J-RAW-LEN TO JN-LEN(J-TMP-IDX)
                 PERFORM P-ATTACH
                 MOVE 0 TO J-PUSHED
              WHEN "t"
                 PERFORM P-LITERAL-TRUE
                 IF J-FAIL = 1
                    EXIT PARAGRAPH
                 END-IF
                 PERFORM P-NEW-NODE
                 IF J-FAIL = 1
                    EXIT PARAGRAPH
                 END-IF
                 MOVE 5 TO JN-TYPE(J-TMP-IDX)
                 MOVE J-RAW-START TO JN-START(J-TMP-IDX)
                 MOVE 4 TO JN-LEN(J-TMP-IDX)
                 PERFORM P-ATTACH
                 MOVE 0 TO J-PUSHED
              WHEN "f"
                 PERFORM P-LITERAL-FALSE
                 IF J-FAIL = 1
                    EXIT PARAGRAPH
                 END-IF
                 PERFORM P-NEW-NODE
                 IF J-FAIL = 1
                    EXIT PARAGRAPH
                 END-IF
                 MOVE 6 TO JN-TYPE(J-TMP-IDX)
                 MOVE J-RAW-START TO JN-START(J-TMP-IDX)
                 MOVE 5 TO JN-LEN(J-TMP-IDX)
                 PERFORM P-ATTACH
                 MOVE 0 TO J-PUSHED
              WHEN "n"
                 PERFORM P-LITERAL-NULL
                 IF J-FAIL = 1
                    EXIT PARAGRAPH
                 END-IF
                 PERFORM P-NEW-NODE
                 IF J-FAIL = 1
                    EXIT PARAGRAPH
                 END-IF
                 MOVE 7 TO JN-TYPE(J-TMP-IDX)
                 MOVE J-RAW-START TO JN-START(J-TMP-IDX)
                 MOVE 4 TO JN-LEN(J-TMP-IDX)
                 PERFORM P-ATTACH
                 MOVE 0 TO J-PUSHED
              WHEN "-"
                 PERFORM P-SCAN-NUMBER
                 IF J-FAIL = 1
                    EXIT PARAGRAPH
                 END-IF
                 PERFORM P-NEW-NODE
                 IF J-FAIL = 1
                    EXIT PARAGRAPH
                 END-IF
                 MOVE 4 TO JN-TYPE(J-TMP-IDX)
                 MOVE J-RAW-START TO JN-START(J-TMP-IDX)
                 MOVE J-RAW-LEN TO JN-LEN(J-TMP-IDX)
                 PERFORM P-ATTACH
                 MOVE 0 TO J-PUSHED
              WHEN OTHER
                 IF J-TMP-CH >= "0" AND J-TMP-CH <= "9"
                    PERFORM P-SCAN-NUMBER
                    IF J-FAIL = 1
                       EXIT PARAGRAPH
                    END-IF
                    PERFORM P-NEW-NODE
                    IF J-FAIL = 1
                       EXIT PARAGRAPH
                    END-IF
                    MOVE 4 TO JN-TYPE(J-TMP-IDX)
                    MOVE J-RAW-START TO JN-START(J-TMP-IDX)
                    MOVE J-RAW-LEN TO JN-LEN(J-TMP-IDX)
                    PERFORM P-ATTACH
                    MOVE 0 TO J-PUSHED
                 ELSE
                    MOVE "syntax" TO J-ERR
                    PERFORM P-SET-ERR
                 END-IF
           END-EVALUATE
           EXIT.

       P-LITERAL-TRUE.
           IF J-POS + 3 > J-LEN OR J-SRC(J-POS:4) NOT = "true"
              MOVE "syntax" TO J-ERR
              PERFORM P-SET-ERR
           ELSE
              MOVE J-POS TO J-RAW-START
              ADD 4 TO J-POS
           END-IF
           EXIT.

       P-LITERAL-FALSE.
           IF J-POS + 4 > J-LEN OR J-SRC(J-POS:5) NOT = "false"
              MOVE "syntax" TO J-ERR
              PERFORM P-SET-ERR
           ELSE
              MOVE J-POS TO J-RAW-START
              ADD 5 TO J-POS
           END-IF
           EXIT.

       P-LITERAL-NULL.
           IF J-POS + 3 > J-LEN OR J-SRC(J-POS:4) NOT = "null"
              MOVE "syntax" TO J-ERR
              PERFORM P-SET-ERR
           ELSE
              MOVE J-POS TO J-RAW-START
              ADD 4 TO J-POS
           END-IF
           EXIT.

       P-SCAN-STRING.
           MOVE J-POS TO J-RAW-START
           ADD 1 TO J-POS
           MOVE J-POS TO J-SCAN-POS
           PERFORM UNTIL J-FAIL = 1
              IF J-POS > J-LEN
                 MOVE "unterminated_string" TO J-ERR
                 PERFORM P-SET-ERR
                 EXIT PERFORM
              END-IF
              MOVE J-SRC(J-POS:1) TO J-TMP-CH
              MOVE FUNCTION ORD(J-TMP-CH) TO J-TMP-ORD
              SUBTRACT 1 FROM J-TMP-ORD
              EVALUATE TRUE
                 WHEN J-TMP-ORD = 34
                    MOVE J-SCAN-POS TO J-RAW-START
                    COMPUTE J-RAW-LEN = J-POS - J-RAW-START
                    ADD 1 TO J-POS
                    EXIT PERFORM
                 WHEN J-TMP-ORD < 32
                    MOVE "control_char" TO J-ERR
                    PERFORM P-SET-ERR
                    EXIT PERFORM
                 WHEN J-TMP-ORD = 92
                    PERFORM P-SCAN-ESCAPE
                 WHEN J-TMP-ORD < 128
                    ADD 1 TO J-POS
                 WHEN OTHER
                    PERFORM P-SCAN-UTF8
              END-EVALUATE
           END-PERFORM
           EXIT.

       P-SCAN-ESCAPE.
           ADD 1 TO J-POS
           IF J-POS > J-LEN
              MOVE "invalid_escape" TO J-ERR
              PERFORM P-SET-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE J-SRC(J-POS:1) TO J-TMP-CH
           EVALUATE J-TMP-CH
              WHEN X"22" WHEN X"5C" WHEN "/"
                 ADD 1 TO J-POS
              WHEN "b" WHEN "f" WHEN "n" WHEN "r" WHEN "t"
                 ADD 1 TO J-POS
              WHEN "u"
                 ADD 1 TO J-POS
                 PERFORM P-HEX4
                 IF J-FAIL = 1
                    EXIT PARAGRAPH
                 END-IF
                 MOVE J-HEX-VAL TO J-UNIT
                 IF J-UNIT >= 55296 AND J-UNIT <= 56319
                    IF J-POS + 1 > J-LEN OR
                       J-SRC(J-POS:2) NOT = X"5C75"
                       MOVE "invalid_escape" TO J-ERR
                       PERFORM P-SET-ERR
                       EXIT PARAGRAPH
                    END-IF
                    ADD 2 TO J-POS
                    PERFORM P-HEX4
                    IF J-FAIL = 1
                       EXIT PARAGRAPH
                    END-IF
                    MOVE J-HEX-VAL TO J-UNIT2
                    IF J-UNIT2 < 56320 OR J-UNIT2 > 57343
                       MOVE "invalid_escape" TO J-ERR
                       PERFORM P-SET-ERR
                       EXIT PARAGRAPH
                    END-IF
                 END-IF
                 IF J-UNIT >= 56320 AND J-UNIT <= 57343
                    MOVE "invalid_escape" TO J-ERR
                    PERFORM P-SET-ERR
                    EXIT PARAGRAPH
                 END-IF
              WHEN OTHER
                 MOVE "invalid_escape" TO J-ERR
                 PERFORM P-SET-ERR
           END-EVALUATE
           EXIT.

       P-HEX4.
           MOVE 0 TO J-HEX-VAL
           MOVE 1 TO J-HEX-OK
           PERFORM VARYING J-HEX-POS FROM 1 BY 1 UNTIL J-HEX-POS > 4
              IF J-POS > J-LEN
                 MOVE 0 TO J-HEX-OK
                 EXIT PERFORM
              END-IF
              MOVE J-SRC(J-POS:1) TO J-HEX-CH
              PERFORM P-HEX-DIGIT
              IF J-HEX-OK = 0
                 EXIT PERFORM
              END-IF
              COMPUTE J-HEX-VAL = J-HEX-VAL * 16 + J-HEX-D
              ADD 1 TO J-POS
           END-PERFORM
           IF J-HEX-OK = 0
              MOVE "invalid_escape" TO J-ERR
              PERFORM P-SET-ERR
           END-IF
           EXIT.

       P-HEX-DIGIT.
           MOVE 0 TO J-HEX-OK
           MOVE FUNCTION ORD(J-HEX-CH) TO J-TMP-ORD
           SUBTRACT 1 FROM J-TMP-ORD
           EVALUATE TRUE
              WHEN J-TMP-ORD >= 48 AND J-TMP-ORD <= 57
                 COMPUTE J-HEX-D = J-TMP-ORD - 48
                 MOVE 1 TO J-HEX-OK
              WHEN J-TMP-ORD >= 65 AND J-TMP-ORD <= 70
                 COMPUTE J-HEX-D = J-TMP-ORD - 55
                 MOVE 1 TO J-HEX-OK
              WHEN J-TMP-ORD >= 97 AND J-TMP-ORD <= 102
                 COMPUTE J-HEX-D = J-TMP-ORD - 87
                 MOVE 1 TO J-HEX-OK
           END-EVALUATE
           EXIT.

       P-SCAN-UTF8.
           MOVE J-TMP-ORD TO J-TMP-VAL
           EVALUATE TRUE
              WHEN J-TMP-VAL >= 194 AND J-TMP-VAL <= 223
                 ADD 1 TO J-POS
                 MOVE 128 TO J-UTF8-LO
                 MOVE 191 TO J-UTF8-HI
                 PERFORM P-UTF8-RANGE
                 ADD 1 TO J-POS
              WHEN J-TMP-VAL >= 224 AND J-TMP-VAL <= 239
                 ADD 1 TO J-POS
                 MOVE 128 TO J-UTF8-LO
                 MOVE 191 TO J-UTF8-HI
                 IF J-TMP-VAL = 224
                    MOVE 160 TO J-UTF8-LO
                 END-IF
                 IF J-TMP-VAL = 237
                    MOVE 159 TO J-UTF8-HI
                 END-IF
                 PERFORM P-UTF8-RANGE
                 ADD 1 TO J-POS
                 MOVE 128 TO J-UTF8-LO
                 MOVE 191 TO J-UTF8-HI
                 PERFORM P-UTF8-RANGE
                 ADD 1 TO J-POS
              WHEN J-TMP-VAL >= 240 AND J-TMP-VAL <= 244
                 ADD 1 TO J-POS
                 MOVE 128 TO J-UTF8-LO
                 MOVE 191 TO J-UTF8-HI
                 IF J-TMP-VAL = 240
                    MOVE 144 TO J-UTF8-LO
                 END-IF
                 IF J-TMP-VAL = 244
                    MOVE 143 TO J-UTF8-HI
                 END-IF
                 PERFORM P-UTF8-RANGE
                 ADD 1 TO J-POS
                 MOVE 128 TO J-UTF8-LO
                 MOVE 191 TO J-UTF8-HI
                 PERFORM P-UTF8-RANGE
                 ADD 1 TO J-POS
                 PERFORM P-UTF8-RANGE
                 ADD 1 TO J-POS
              WHEN OTHER
                 MOVE "invalid_utf8" TO J-ERR
                 PERFORM P-SET-ERR
           END-EVALUATE
           EXIT.

       P-UTF8-RANGE.
           IF J-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           IF J-POS > J-LEN
              MOVE "invalid_utf8" TO J-ERR
              PERFORM P-SET-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE FUNCTION ORD(J-SRC(J-POS:1)) TO J-TMP-VAL2
           SUBTRACT 1 FROM J-TMP-VAL2
           IF J-TMP-VAL2 < J-UTF8-LO OR J-TMP-VAL2 > J-UTF8-HI
              MOVE "invalid_utf8" TO J-ERR
              PERFORM P-SET-ERR
              EXIT PARAGRAPH
           END-IF
           EXIT.

       P-SCAN-NUMBER.
           MOVE J-POS TO J-RAW-START
           IF J-SRC(J-POS:1) = "-"
              ADD 1 TO J-POS
           END-IF
           IF J-POS > J-LEN
              MOVE "invalid_number" TO J-ERR
              PERFORM P-SET-ERR
              EXIT
           END-IF
           MOVE J-SRC(J-POS:1) TO J-TMP-CH
           EVALUATE TRUE
              WHEN J-TMP-CH = "0"
                 ADD 1 TO J-POS
              WHEN J-TMP-CH >= "1" AND J-TMP-CH <= "9"
                 PERFORM P-NUM-DIGITS
              WHEN OTHER
                 MOVE "invalid_number" TO J-ERR
                 PERFORM P-SET-ERR
                 EXIT PARAGRAPH
           END-EVALUATE
           IF J-POS <= J-LEN
              IF J-SRC(J-POS:1) = "."
                 ADD 1 TO J-POS
                 IF J-POS > J-LEN OR J-SRC(J-POS:1) < "0" OR
                    J-SRC(J-POS:1) > "9"
                    MOVE "invalid_number" TO J-ERR
                    PERFORM P-SET-ERR
                    EXIT
                 END-IF
                 PERFORM P-NUM-DIGITS
              END-IF
           END-IF
           IF J-POS <= J-LEN
              IF J-SRC(J-POS:1) = "e" OR J-SRC(J-POS:1) = "E"
                 ADD 1 TO J-POS
                 IF J-POS <= J-LEN
                    IF J-SRC(J-POS:1) = "+" OR J-SRC(J-POS:1) = "-"
                       ADD 1 TO J-POS
                    END-IF
                 END-IF
                 IF J-POS > J-LEN OR J-SRC(J-POS:1) < "0" OR
                    J-SRC(J-POS:1) > "9"
                    MOVE "invalid_number" TO J-ERR
                    PERFORM P-SET-ERR
                    EXIT
                 END-IF
                 PERFORM P-NUM-DIGITS
              END-IF
           END-IF
           COMPUTE J-RAW-LEN = J-POS - J-RAW-START
           EXIT.

       P-NUM-DIGITS.
           PERFORM UNTIL J-POS > J-LEN
              MOVE J-SRC(J-POS:1) TO J-TMP-CH
              IF J-TMP-CH >= "0" AND J-TMP-CH <= "9"
                 ADD 1 TO J-POS
              ELSE
                 EXIT PERFORM
              END-IF
           END-PERFORM
           EXIT.

       P-CONTAINER-STEP.
           MOVE JS-NODE(J-DEPTH) TO J-TMP-IDX
           IF JS-TYPE(J-DEPTH) = 2
              PERFORM P-ARRAY-STEP
           ELSE
              PERFORM P-OBJECT-STEP
           END-IF
           EXIT.

       P-CLOSE-CONTAINER.
           MOVE JS-NODE(J-DEPTH) TO J-TMP-IDX
           COMPUTE JN-LEN(J-TMP-IDX) = J-POS - JN-START(J-TMP-IDX)
           SUBTRACT 1 FROM J-DEPTH
           EXIT.

       P-ARRAY-STEP.
           EVALUATE JS-STATE(J-DEPTH)
              WHEN 0
                 PERFORM P-SKIP-WS
                 IF J-POS > J-LEN
                    MOVE "unterminated_array" TO J-ERR
                    PERFORM P-SET-ERR
                 ELSE
                    IF J-SRC(J-POS:1) = "]"
                       ADD 1 TO J-POS
                       PERFORM P-CLOSE-CONTAINER
                    ELSE
                       MOVE 1 TO JS-STATE(J-DEPTH)
                       MOVE J-TMP-IDX TO J-PARENT
                       MOVE 0 TO J-PKEY-START
                       MOVE 0 TO J-PKEY-LEN
                       PERFORM P-PARSE-VALUE
                    END-IF
                 END-IF
              WHEN 1
                 PERFORM P-SKIP-WS
                 IF J-POS > J-LEN
                    MOVE "unterminated_array" TO J-ERR
                    PERFORM P-SET-ERR
                 ELSE
                    MOVE J-SRC(J-POS:1) TO J-TMP-CH
                    EVALUATE J-TMP-CH
                       WHEN ","
                          ADD 1 TO J-POS
                          MOVE 2 TO JS-STATE(J-DEPTH)
                       WHEN "]"
                          ADD 1 TO J-POS
                          PERFORM P-CLOSE-CONTAINER
                       WHEN OTHER
                          MOVE "expected_comma_or_end" TO J-ERR
                          PERFORM P-SET-ERR
                    END-EVALUATE
                 END-IF
              WHEN 2
                 PERFORM P-SKIP-WS
                 MOVE 1 TO JS-STATE(J-DEPTH)
                 MOVE J-TMP-IDX TO J-PARENT
                 MOVE 0 TO J-PKEY-START
                 MOVE 0 TO J-PKEY-LEN
                 PERFORM P-PARSE-VALUE
              WHEN OTHER
                 MOVE "syntax" TO J-ERR
                 PERFORM P-SET-ERR
           END-EVALUATE
           EXIT.

       P-OBJECT-STEP.
           EVALUATE JS-STATE(J-DEPTH)
              WHEN 0
                 PERFORM P-SKIP-WS
                 IF J-POS > J-LEN
                    MOVE "unterminated_object" TO J-ERR
                    PERFORM P-SET-ERR
                 ELSE
                    IF J-SRC(J-POS:1) = "}"
                       ADD 1 TO J-POS
                       PERFORM P-CLOSE-CONTAINER
                    ELSE
                       PERFORM P-OBJECT-KEY
                       IF J-FAIL = 0
                          MOVE J-PKEY-START TO JS-KSTART(J-DEPTH)
                          MOVE J-PKEY-LEN TO JS-KLEN(J-DEPTH)
                          MOVE 1 TO JS-STATE(J-DEPTH)
                       END-IF
                    END-IF
                 END-IF
              WHEN 1
                 PERFORM P-SKIP-WS
                 IF J-POS > J-LEN OR J-SRC(J-POS:1) NOT = ":"
                    MOVE "expected_colon" TO J-ERR
                    PERFORM P-SET-ERR
                 ELSE
                    ADD 1 TO J-POS
                    MOVE 2 TO JS-STATE(J-DEPTH)
                 END-IF
              WHEN 2
                 PERFORM P-SKIP-WS
                 MOVE 3 TO JS-STATE(J-DEPTH)
                 MOVE J-TMP-IDX TO J-PARENT
                 MOVE JS-KSTART(J-DEPTH) TO J-PKEY-START
                 MOVE JS-KLEN(J-DEPTH) TO J-PKEY-LEN
                 PERFORM P-PARSE-VALUE
              WHEN 3
                 PERFORM P-SKIP-WS
                 IF J-POS > J-LEN
                    MOVE "unterminated_object" TO J-ERR
                    PERFORM P-SET-ERR
                 ELSE
                    MOVE J-SRC(J-POS:1) TO J-TMP-CH
                    EVALUATE J-TMP-CH
                       WHEN ","
                          ADD 1 TO J-POS
                          MOVE 4 TO JS-STATE(J-DEPTH)
                       WHEN "}"
                          ADD 1 TO J-POS
                          PERFORM P-CLOSE-CONTAINER
                       WHEN OTHER
                          MOVE "expected_comma_or_end" TO J-ERR
                          PERFORM P-SET-ERR
                    END-EVALUATE
                 END-IF
              WHEN 4
                 PERFORM P-SKIP-WS
                 IF J-POS > J-LEN
                    MOVE "unterminated_object" TO J-ERR
                    PERFORM P-SET-ERR
                 ELSE
                    IF J-SRC(J-POS:1) = "}"
                       MOVE "expected_key" TO J-ERR
                       PERFORM P-SET-ERR
                    ELSE
                       PERFORM P-OBJECT-KEY
                       IF J-FAIL = 0
                          MOVE J-PKEY-START TO JS-KSTART(J-DEPTH)
                          MOVE J-PKEY-LEN TO JS-KLEN(J-DEPTH)
                          MOVE 1 TO JS-STATE(J-DEPTH)
                       END-IF
                    END-IF
                 END-IF
              WHEN OTHER
                 MOVE "syntax" TO J-ERR
                 PERFORM P-SET-ERR
           END-EVALUATE
           EXIT.

       P-OBJECT-KEY.
           PERFORM P-SKIP-WS
           IF J-POS > J-LEN OR J-SRC(J-POS:1) NOT = X"22"
              MOVE "expected_key" TO J-ERR
              PERFORM P-SET-ERR
              EXIT
           END-IF
           PERFORM P-SCAN-STRING
           IF J-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO J-U-MODE
           MOVE J-RAW-START TO J-U-START
           MOVE J-RAW-LEN TO J-U-LEN
           COMPUTE J-U-MAX = J-KEY-CAP - J-KEY-USED
           MOVE 0 TO J-U-OUT
           PERFORM P-UNESCAPE
           IF J-FAIL = 1
              EXIT PARAGRAPH
           END-IF
           COMPUTE J-PKEY-START = J-KEY-USED + 1
           MOVE J-U-OUT TO J-PKEY-LEN
           ADD J-U-OUT TO J-KEY-USED
           PERFORM P-CHECK-DUP
           EXIT.

       P-CHECK-DUP.
           MOVE 0 TO J-TMP-PREV
           MOVE JN-FIRST(J-TMP-IDX) TO J-TMP-IDX2
           PERFORM UNTIL J-TMP-IDX2 = 0
              IF JN-KLEN(J-TMP-IDX2) = J-PKEY-LEN
                 IF J-PKEY-LEN > 0
                    IF J-KEYS(JN-KSTART(J-TMP-IDX2):JN-KLEN(J-TMP-IDX2))
                       = J-KEYS(J-PKEY-START:J-PKEY-LEN)
                       PERFORM P-DUP-FOUND
                       EXIT PERFORM
                    END-IF
                 ELSE
                    PERFORM P-DUP-FOUND
                    EXIT PERFORM
                 END-IF
              END-IF
              MOVE J-TMP-IDX2 TO J-TMP-PREV
              MOVE JN-NEXT(J-TMP-IDX2) TO J-TMP-IDX2
           END-PERFORM
           EXIT.

       P-DUP-FOUND.
           IF J-ALLOW-DUP = 0
              MOVE "duplicate_key" TO J-ERR
              PERFORM P-SET-ERR
              EXIT PARAGRAPH
           END-IF
      * Last duplicate wins: detach the earlier entry so lookups and
      * serialization see only the newest value.
           IF J-TMP-PREV = 0
              MOVE JN-NEXT(J-TMP-IDX2) TO JN-FIRST(J-TMP-IDX)
           ELSE
              MOVE JN-NEXT(J-TMP-IDX2) TO JN-NEXT(J-TMP-PREV)
           END-IF
           IF JN-LAST(J-TMP-IDX) = J-TMP-IDX2
              MOVE J-TMP-PREV TO JN-LAST(J-TMP-IDX)
           END-IF
           SUBTRACT 1 FROM JN-COUNT(J-TMP-IDX)
           EXIT.

       P-UNESCAPE.
           MOVE J-U-START TO J-U-IN
           COMPUTE J-U-END = J-U-START + J-U-LEN - 1
           MOVE 0 TO J-U-OUT
           PERFORM UNTIL J-U-IN > J-U-END OR J-FAIL = 1
              IF J-U-OUT >= J-U-MAX
                 MOVE "string_too_long" TO J-ERR
                 PERFORM P-SET-ERR
                 EXIT PERFORM
              END-IF
              MOVE J-SRC(J-U-IN:1) TO J-U-CH
              MOVE FUNCTION ORD(J-U-CH) TO J-U-ORD
              SUBTRACT 1 FROM J-U-ORD
              IF J-U-ORD NOT = 92
                 PERFORM P-U-PUT
                 ADD 1 TO J-U-IN
              ELSE
                 ADD 1 TO J-U-IN
                 IF J-U-IN > J-U-END
                    MOVE "invalid_escape" TO J-ERR
                    PERFORM P-SET-ERR
                    EXIT PERFORM
                 END-IF
                 MOVE J-SRC(J-U-IN:1) TO J-U-CH
                 MOVE FUNCTION ORD(J-U-CH) TO J-U-ORD
                 SUBTRACT 1 FROM J-U-ORD
                 EVALUATE J-U-ORD
                    WHEN 34
                       MOVE X"22" TO J-U-CH
                       PERFORM P-U-PUT
                       ADD 1 TO J-U-IN
                    WHEN 92
                       MOVE X"5C" TO J-U-CH
                       PERFORM P-U-PUT
                       ADD 1 TO J-U-IN
                    WHEN 47
                       MOVE "/" TO J-U-CH
                       PERFORM P-U-PUT
                       ADD 1 TO J-U-IN
                    WHEN 98
                       MOVE X"08" TO J-U-CH
                       PERFORM P-U-PUT
                       ADD 1 TO J-U-IN
                    WHEN 102
                       MOVE X"0C" TO J-U-CH
                       PERFORM P-U-PUT
                       ADD 1 TO J-U-IN
                    WHEN 110
                       MOVE X"0A" TO J-U-CH
                       PERFORM P-U-PUT
                       ADD 1 TO J-U-IN
                    WHEN 114
                       MOVE X"0D" TO J-U-CH
                       PERFORM P-U-PUT
                       ADD 1 TO J-U-IN
                    WHEN 116
                       MOVE X"09" TO J-U-CH
                       PERFORM P-U-PUT
                       ADD 1 TO J-U-IN
                    WHEN 117
                       ADD 1 TO J-U-IN
                       PERFORM P-U-HEX4
                       IF J-FAIL = 1
                          EXIT PERFORM
                       END-IF
                       MOVE J-HEX-VAL TO J-UNIT
                       IF J-UNIT >= 55296 AND J-UNIT <= 56319
                          IF J-U-IN + 5 > J-U-END
                             MOVE "invalid_escape" TO J-ERR
                             PERFORM P-SET-ERR
                             EXIT PERFORM
                          END-IF
                          ADD 2 TO J-U-IN
                          PERFORM P-U-HEX4
                          IF J-FAIL = 1
                             EXIT PERFORM
                          END-IF
                          MOVE J-HEX-VAL TO J-UNIT2
                          COMPUTE J-CODEPOINT =
                             65536 + (J-UNIT - 55296) * 1024
                             + (J-UNIT2 - 56320)
                       ELSE
                          MOVE J-UNIT TO J-CODEPOINT
                       END-IF
                       PERFORM P-U-UTF8
                    WHEN OTHER
                       MOVE "invalid_escape" TO J-ERR
                       PERFORM P-SET-ERR
                 END-EVALUATE
              END-IF
           END-PERFORM
           EXIT.

      * Decode four hex digits at J-U-IN without touching the parser
      * position J-POS, which still points past the enclosing string.
       P-U-HEX4.
           MOVE 0 TO J-HEX-VAL
           MOVE 1 TO J-HEX-OK
           PERFORM VARYING J-HEX-POS FROM 1 BY 1 UNTIL J-HEX-POS > 4
              IF J-U-IN > J-U-END
                 MOVE 0 TO J-HEX-OK
                 EXIT PERFORM
              END-IF
              MOVE J-SRC(J-U-IN:1) TO J-HEX-CH
              PERFORM P-HEX-DIGIT
              IF J-HEX-OK = 0
                 EXIT PERFORM
              END-IF
              COMPUTE J-HEX-VAL = J-HEX-VAL * 16 + J-HEX-D
              ADD 1 TO J-U-IN
           END-PERFORM
           IF J-HEX-OK = 0
              MOVE "invalid_escape" TO J-ERR
              PERFORM P-SET-ERR
           END-IF
           EXIT.

       P-U-PUT.
           ADD 1 TO J-U-OUT
           IF J-U-MODE = 1
              MOVE J-U-CH TO J-KEYS(J-KEY-USED + J-U-OUT:1)
           ELSE
              MOVE J-U-CH TO L-OUT(J-U-OUT:1)
           END-IF
           EXIT.

       P-U-UTF8.
           EVALUATE TRUE
              WHEN J-CODEPOINT < 128
                 MOVE J-CODEPOINT TO J-U-BYTE
                 PERFORM P-U-UTF8-BYTE
              WHEN J-CODEPOINT < 2048
                 COMPUTE J-U-B1 = 192 + J-CODEPOINT / 64
                 COMPUTE J-U-B2 = 128 +
                    FUNCTION MOD(J-CODEPOINT, 64)
                 MOVE J-U-B1 TO J-U-BYTE
                 PERFORM P-U-UTF8-BYTE
                 MOVE J-U-B2 TO J-U-BYTE
                 PERFORM P-U-UTF8-BYTE
              WHEN J-CODEPOINT < 65536
                 COMPUTE J-U-B1 = 224 + J-CODEPOINT / 4096
                 COMPUTE J-U-B2 = 128 +
                    FUNCTION MOD(J-CODEPOINT / 64, 64)
                 COMPUTE J-U-B3 = 128 +
                    FUNCTION MOD(J-CODEPOINT, 64)
                 MOVE J-U-B1 TO J-U-BYTE
                 PERFORM P-U-UTF8-BYTE
                 MOVE J-U-B2 TO J-U-BYTE
                 PERFORM P-U-UTF8-BYTE
                 MOVE J-U-B3 TO J-U-BYTE
                 PERFORM P-U-UTF8-BYTE
              WHEN OTHER
                 COMPUTE J-U-B1 = 240 + J-CODEPOINT / 262144
                 COMPUTE J-U-B2 = 128 +
                    FUNCTION MOD(J-CODEPOINT / 4096, 64)
                 COMPUTE J-U-B3 = 128 +
                    FUNCTION MOD(J-CODEPOINT / 64, 64)
                 COMPUTE J-U-B4 = 128 +
                    FUNCTION MOD(J-CODEPOINT, 64)
                 MOVE J-U-B1 TO J-U-BYTE
                 PERFORM P-U-UTF8-BYTE
                 MOVE J-U-B2 TO J-U-BYTE
                 PERFORM P-U-UTF8-BYTE
                 MOVE J-U-B3 TO J-U-BYTE
                 PERFORM P-U-UTF8-BYTE
                 MOVE J-U-B4 TO J-U-BYTE
                 PERFORM P-U-UTF8-BYTE
           END-EVALUATE
           EXIT.

       P-U-UTF8-BYTE.
           IF J-U-OUT >= J-U-MAX
              MOVE "string_too_long" TO J-ERR
              PERFORM P-SET-ERR
              EXIT PARAGRAPH
           END-IF
           MOVE J-U-BYTE TO J-TMP-VAL
           IF J-TMP-VAL > 255
              MOVE 0 TO J-TMP-VAL
           END-IF
           ADD 1 TO J-U-OUT
           IF J-U-MODE = 1
              MOVE FUNCTION CHAR(J-TMP-VAL + 1)
                TO J-KEYS(J-KEY-USED + J-U-OUT:1)
           ELSE
              MOVE FUNCTION CHAR(J-TMP-VAL + 1)
                 TO L-OUT(J-U-OUT:1)
           END-IF
           EXIT.

       P-PARSE-INT-RAW.
           MOVE 0 TO J-INT-ACC
           MOVE 0 TO J-INT-NEG
           MOVE 0 TO J-INT-OK
           MOVE 1 TO J-NUM-I
           IF J-RAW-LEN < 1
              EXIT PARAGRAPH
           END-IF
           IF J-SRC(J-RAW-START:1) = "-"
              MOVE 1 TO J-INT-NEG
              ADD 1 TO J-NUM-I
           END-IF
           IF J-NUM-I > J-RAW-LEN
              EXIT PARAGRAPH
           END-IF
           PERFORM UNTIL J-NUM-I > J-RAW-LEN
              MOVE J-SRC(J-RAW-START + J-NUM-I - 1:1) TO J-NUM-CH
              MOVE FUNCTION ORD(J-NUM-CH) TO J-NUM-ORD
              SUBTRACT 1 FROM J-NUM-ORD
              IF J-NUM-ORD < 48 OR J-NUM-ORD > 57
                 EXIT PERFORM
              END-IF
              COMPUTE J-INT-DIGIT = J-NUM-ORD - 48
              IF J-INT-ACC > (J-INT-MAX - J-INT-DIGIT) / 10
                 EXIT PERFORM
              END-IF
              COMPUTE J-INT-ACC = J-INT-ACC * 10 + J-INT-DIGIT
              ADD 1 TO J-NUM-I
           END-PERFORM
           IF J-NUM-I > J-RAW-LEN
              IF J-INT-NEG = 1
                 COMPUTE J-INT-ACC = 0 - J-INT-ACC
              END-IF
              MOVE 1 TO J-INT-OK
           END-IF
           EXIT.

       P-ESC-APPEND.
           IF J-ESC-OUT >= J-ESC-LIMIT
              MOVE "string_too_long" TO J-ERR
              MOVE 1 TO J-FAIL
              EXIT PARAGRAPH
           END-IF
           ADD 1 TO J-ESC-OUT
           MOVE J-TMP-CH TO L-OUT(J-ESC-OUT:1)
           EXIT.

       P-ESC-HEX.
           IF J-HEX-VAL < 10
              MOVE FUNCTION CHAR(J-HEX-VAL + 49) TO J-TMP-CH
           ELSE
              MOVE FUNCTION CHAR(J-HEX-VAL + 88) TO J-TMP-CH
           END-IF
           PERFORM P-ESC-APPEND
           EXIT.

       END PROGRAM JSON.
