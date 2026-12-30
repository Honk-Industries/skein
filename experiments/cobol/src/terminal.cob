       IDENTIFICATION DIVISION.
       PROGRAM-ID. TERMINAL.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 TM-FD PIC S9(9) COMP-5 VALUE 1.
       01 TM-ERR PIC S9(9) COMP-5.
       01 TM-ROWS PIC S9(9) COMP-5.
       01 TM-COLS PIC S9(9) COMP-5.
       01 TM-TMO PIC S9(9) COMP-5 VALUE 100.
       01 TM-BUF PIC X(256).
       01 TM-MAX PIC S9(9) COMP-5 VALUE 256.
       01 TM-N PIC S9(9) COMP-5.
       01 TM-I PIC S9(9) COMP-5.
       01 TM-J PIC S9(9) COMP-5.
       01 TM-K PIC S9(9) COMP-5.
       01 TM-CH PIC X.
       01 TM-ORD PIC S9(9) COMP-5.
       01 TM-QUIT PIC S9(4) COMP-5 VALUE 0.
       01 TM-DIRTY PIC S9(4) COMP-5 VALUE 1.
       01 TM-INPUT PIC X(1024).
       01 TM-INPUTLEN PIC S9(9) COMP-5 VALUE 0.
       01 TM-LINE PIC X(1024).
       01 TM-LINELEN PIC S9(9) COMP-5.
       01 TM-SAN PIC X(1024).
       01 TM-SANLEN PIC S9(9) COMP-5.
       01 TM-TRANSCRIPT PIC X(65536).
       01 TM-TRANSLEN PIC S9(9) COMP-5 VALUE 0.
       01 TM-LINES PIC S9(9) COMP-5 VALUE 0.
       01 TM-SCROLL PIC S9(9) COMP-5 VALUE 0.
       01 TM-OUT PIC X(65536).
       01 TM-OUTLEN PIC S9(9) COMP-5.
       01 TM-ESC PIC S9(4) COMP-5.
       01 TM-CSI PIC S9(4) COMP-5.
       01 TM-ROW PIC S9(9) COMP-5.
       01 TM-START PIC S9(9) COMP-5.
       01 TM-END PIC S9(9) COMP-5.
       01 TM-TMP PIC X(1024).
       01 TM-TMPLEN PIC S9(9) COMP-5.
       PROCEDURE DIVISION.
           CALL "sp_term_enter_raw" USING TM-FD TM-ERR
           IF TM-ERR NOT = 0
              DISPLAY "terminal: cannot enter raw mode"
              STOP RUN
           END-IF
           PERFORM TM-ENTER-SCREEN
           PERFORM UNTIL TM-QUIT = 1
              CALL "sp_term_size" USING TM-FD TM-ROWS TM-COLS
              IF TM-DIRTY = 1
                 PERFORM TM-RENDER
                 MOVE 0 TO TM-DIRTY
              END-IF
              MOVE 256 TO TM-MAX
              CALL "sp_term_read" USING TM-FD TM-TMO TM-BUF TM-MAX
                TM-ERR RETURNING TM-N
              IF TM-N > 0
                 PERFORM VARYING TM-I FROM 1 BY 1 UNTIL TM-I > TM-N
                    MOVE TM-BUF(TM-I:1) TO TM-CH
                    MOVE FUNCTION ORD(TM-CH) TO TM-ORD
                    SUBTRACT 1 FROM TM-ORD
                    PERFORM TM-KEY
                 END-PERFORM
              END-IF
           END-PERFORM
           PERFORM TM-LEAVE-SCREEN
           CALL "sp_term_leave_raw" USING TM-FD
           STOP RUN.

       TM-ENTER-SCREEN.
           MOVE SPACES TO TM-OUT
           MOVE X"1B5B3F3130343968" TO TM-OUT(1:8)
           MOVE X"1B5B3F32356C" TO TM-OUT(9:6)
           MOVE 14 TO TM-OUTLEN
           CALL "sp_term_write" USING TM-FD TM-OUT TM-OUTLEN
           EXIT.

       TM-LEAVE-SCREEN.
           MOVE SPACES TO TM-OUT
           MOVE X"1B5B3F323568" TO TM-OUT(1:6)
           MOVE X"1B5B3F313034396C" TO TM-OUT(7:8)
           MOVE 14 TO TM-OUTLEN
           CALL "sp_term_write" USING TM-FD TM-OUT TM-OUTLEN
           EXIT.

       TM-KEY.
           IF TM-CSI = 1
              IF TM-ORD >= 64 AND TM-ORD <= 126
                 MOVE 0 TO TM-CSI
              END-IF
              EXIT PARAGRAPH
           END-IF
           IF TM-ESC = 1
              IF TM-ORD = 91
                 MOVE 1 TO TM-CSI
                 MOVE 0 TO TM-ESC
              ELSE
                 MOVE 0 TO TM-ESC
              END-IF
              EXIT PARAGRAPH
           END-IF
           IF TM-ORD = 27
              MOVE 1 TO TM-ESC
              EXIT PARAGRAPH
           END-IF
           IF TM-ORD = 3 OR TM-ORD = 4
              MOVE 1 TO TM-QUIT
              EXIT PARAGRAPH
           END-IF
           IF TM-ORD = 13 OR TM-ORD = 10
              PERFORM TM-SUBMIT
              MOVE 1 TO TM-DIRTY
              EXIT PARAGRAPH
           END-IF
           IF TM-ORD = 127 OR TM-ORD = 8
              IF TM-INPUTLEN > 0
                 SUBTRACT 1 FROM TM-INPUTLEN
              END-IF
              MOVE 1 TO TM-DIRTY
              EXIT PARAGRAPH
           END-IF
           IF TM-ORD >= 32 AND TM-ORD <= 126
              IF TM-INPUTLEN < 1000 AND TM-INPUTLEN < TM-COLS - 2
                 ADD 1 TO TM-INPUTLEN
                 MOVE TM-CH TO TM-INPUT(TM-INPUTLEN:1)
                 MOVE 1 TO TM-DIRTY
              END-IF
           END-IF
           EXIT.

       TM-SUBMIT.
           MOVE SPACES TO TM-LINE
           MOVE TM-INPUTLEN TO TM-LINELEN
           IF TM-LINELEN > 0
              MOVE TM-INPUT(1:TM-LINELEN) TO TM-LINE(1:TM-LINELEN)
           END-IF
           PERFORM TM-SANITIZE
           MOVE TM-SAN(1:TM-SANLEN) TO TM-TMP(1:TM-SANLEN)
           MOVE TM-SANLEN TO TM-TMPLEN
           IF TM-TMPLEN = 5 AND TM-TMP(1:5) = "/quit"
              MOVE 1 TO TM-QUIT
              EXIT PARAGRAPH
           END-IF
           IF TM-TMPLEN = 6 AND TM-TMP(1:6) = "/clear"
              MOVE 0 TO TM-TRANSLEN TM-LINES TM-SCROLL
              MOVE 0 TO TM-INPUTLEN
              EXIT PARAGRAPH
           END-IF
           PERFORM TM-APPEND-TRANSCRIPT
           MOVE SPACES TO TM-LINE
           MOVE "skein-cobol> " TO TM-LINE(1:13)
           MOVE 13 TO TM-LINELEN
           IF TM-TMPLEN > 0
              MOVE TM-TMP(1:TM-TMPLEN)
                TO TM-LINE(14:TM-TMPLEN)
              ADD TM-TMPLEN TO TM-LINELEN
           END-IF
           PERFORM TM-APPEND-LINE
           MOVE 0 TO TM-INPUTLEN
           MOVE 0 TO TM-SCROLL
           EXIT.

       TM-SANITIZE.
           MOVE SPACES TO TM-SAN
           MOVE 0 TO TM-SANLEN
           PERFORM VARYING TM-J FROM 1 BY 1 UNTIL TM-J > TM-LINELEN
              MOVE TM-LINE(TM-J:1) TO TM-CH
              MOVE FUNCTION ORD(TM-CH) TO TM-ORD
              SUBTRACT 1 FROM TM-ORD
              IF TM-ORD >= 32 AND TM-ORD NOT = 127
                 ADD 1 TO TM-SANLEN
                 MOVE TM-CH TO TM-SAN(TM-SANLEN:1)
              END-IF
           END-PERFORM
           EXIT.

       TM-APPEND-TRANSCRIPT.
           IF TM-TMPLEN > 0
              MOVE TM-TMP(1:TM-TMPLEN)
                TO TM-TRANSCRIPT(TM-TRANSLEN + 1:TM-TMPLEN)
              ADD TM-TMPLEN TO TM-TRANSLEN
              MOVE X"0A" TO TM-TRANSCRIPT(TM-TRANSLEN + 1:1)
              ADD 1 TO TM-TRANSLEN
              ADD 1 TO TM-LINES
           END-IF
           EXIT.

       TM-APPEND-LINE.
           IF TM-LINELEN > 0
              MOVE TM-LINE(1:TM-LINELEN)
                TO TM-TRANSCRIPT(TM-TRANSLEN + 1:TM-LINELEN)
              ADD TM-LINELEN TO TM-TRANSLEN
              MOVE X"0A" TO TM-TRANSCRIPT(TM-TRANSLEN + 1:1)
              ADD 1 TO TM-TRANSLEN
              ADD 1 TO TM-LINES
           END-IF
           EXIT.

       TM-RENDER.
           MOVE SPACES TO TM-OUT
           MOVE 0 TO TM-OUTLEN
           STRING X"1B5B48" X"1B5B324A" DELIMITED BY SIZE
             INTO TM-OUT(1:7)
           END-STRING
           MOVE 7 TO TM-OUTLEN
           STRING "Skein COBOL terminal prototype  (Ctrl-C to quit)"
             DELIMITED BY SIZE INTO TM-OUT(8:48)
           END-STRING
           MOVE 56 TO TM-OUTLEN
           MOVE X"0D0A" TO TM-OUT(TM-OUTLEN + 1:2)
           ADD 2 TO TM-OUTLEN
           COMPUTE TM-START = TM-LINES - TM-ROWS + 4 - TM-SCROLL
           IF TM-START < 1
              MOVE 1 TO TM-START
           END-IF
           MOVE 1 TO TM-ROW
           MOVE 1 TO TM-I
           PERFORM UNTIL TM-I > TM-TRANSLEN OR TM-ROW > TM-ROWS - 2
              MOVE 0 TO TM-END
              PERFORM UNTIL TM-I > TM-TRANSLEN
                 MOVE TM-TRANSCRIPT(TM-I:1) TO TM-CH
                 ADD 1 TO TM-I
                 IF TM-CH = X"0A"
                    EXIT PERFORM
                 END-IF
                 IF TM-CH NOT = X"0D"
                    ADD 1 TO TM-END
                    MOVE TM-CH TO TM-TMP(TM-END:1)
                 END-IF
              END-PERFORM
              IF TM-ROW >= TM-START
                 MOVE 0 TO TM-K
                 PERFORM VARYING TM-J FROM 1 BY 1 UNTIL TM-J > TM-END
                    IF TM-J <= TM-COLS - 1
                       ADD 1 TO TM-K
                       MOVE TM-TMP(TM-J:1) TO TM-OUT(TM-OUTLEN + TM-K:1)
                    END-IF
                 END-PERFORM
                 ADD TM-K TO TM-OUTLEN
                 MOVE X"0D0A" TO TM-OUT(TM-OUTLEN + 1:2)
                 ADD 2 TO TM-OUTLEN
              END-IF
              ADD 1 TO TM-ROW
           END-PERFORM
           STRING "> " DELIMITED BY SIZE
             INTO TM-OUT(TM-OUTLEN + 1:2)
           END-STRING
           ADD 2 TO TM-OUTLEN
           IF TM-INPUTLEN > 0
              MOVE TM-INPUT(1:TM-INPUTLEN)
                TO TM-OUT(TM-OUTLEN + 1:TM-INPUTLEN)
              ADD TM-INPUTLEN TO TM-OUTLEN
           END-IF
           STRING X"1B5B3F323568" DELIMITED BY SIZE
             INTO TM-OUT(TM-OUTLEN + 1:6)
           END-STRING
           ADD 6 TO TM-OUTLEN
           CALL "sp_term_write" USING TM-FD TM-OUT TM-OUTLEN
           EXIT.

       END PROGRAM TERMINAL.
