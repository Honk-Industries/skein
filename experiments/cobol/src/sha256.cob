       IDENTIFICATION DIVISION.
       PROGRAM-ID. SHA256.
       DATA DIVISION.
       WORKING-STORAGE SECTION.
       01 SHA-H.
          05 SHA-HV PIC 9(18) COMP-5 OCCURS 8.
       01 SHA-V.
          05 SHA-VV PIC 9(18) COMP-5 OCCURS 8.
       01 SHA-K.
          05 SHA-KV PIC 9(18) COMP-5 OCCURS 64.
       01 SHA-W.
          05 SHA-WV PIC 9(18) COMP-5 OCCURS 64.
       01 SHA-POW2.
          05 SHA-P2 PIC 9(18) COMP-5 OCCURS 33.
       01 SHA-AND-TAB.
          05 SHA-AND-V PIC 9(2) COMP-5 OCCURS 256.
       01 SHA-READY PIC S9(4) COMP-5 VALUE 0.
       01 SHA-BLOCK PIC X(64).
       01 SHA-BLEN PIC S9(9) COMP-5 VALUE 0.
       01 SHA-TOTAL PIC 9(18) COMP-5 VALUE 0.
       01 SHA-MOD32 PIC 9(18) COMP-5 VALUE 4294967296.
       01 SHA-OP-A PIC 9(18) COMP-5.
       01 SHA-OP-B PIC 9(18) COMP-5.
       01 SHA-OP-N PIC S9(9) COMP-5.
       01 SHA-OP-R PIC 9(18) COMP-5.
       01 SHA-XA PIC 9(18) COMP-5.
       01 SHA-XB PIC 9(18) COMP-5.
       01 SHA-TA PIC 9(18) COMP-5.
       01 SHA-TB PIC 9(18) COMP-5.
       01 SHA-NA PIC S9(9) COMP-5.
       01 SHA-NB PIC S9(9) COMP-5.
       01 SHA-NR PIC S9(9) COMP-5.
       01 SHA-MULT PIC 9(18) COMP-5.
       01 SHA-R1 PIC 9(18) COMP-5.
       01 SHA-R2 PIC 9(18) COMP-5.
       01 SHA-R3 PIC 9(18) COMP-5.
       01 SHA-R4 PIC 9(18) COMP-5.
       01 SHA-IN PIC 9(18) COMP-5.
       01 SHA-OUT PIC 9(18) COMP-5.
       01 SHA-X PIC 9(18) COMP-5.
       01 SHA-Y PIC 9(18) COMP-5.
       01 SHA-Z PIC 9(18) COMP-5.
       01 SHA-T1 PIC 9(18) COMP-5.
       01 SHA-T2 PIC 9(18) COMP-5.
       01 SHA-I PIC S9(9) COMP-5.
       01 SHA-J PIC S9(9) COMP-5.
       01 SHA-CI PIC S9(9) COMP-5.
       01 SHA-CJ PIC S9(9) COMP-5.
       01 SHA-IDX PIC S9(9) COMP-5.
       01 SHA-BYTE PIC S9(9) COMP-5.
       01 SHA-TMP PIC S9(9) COMP-5.
       01 SHA-HEX-IDX PIC S9(9) COMP-5.
       01 SHA-HEX-VAL PIC 9(18) COMP-5.
       01 SHA-HEX-NIB PIC S9(9) COMP-5.
       01 SHA-BITLEN PIC 9(18) COMP-5.
       01 SHA-LEN PIC S9(9) COMP-5.
       01 SHA-BUILD-A PIC S9(9) COMP-5.
       01 SHA-BUILD-B PIC S9(9) COMP-5.
       01 SHA-BUILD-R PIC S9(9) COMP-5.
       01 SHA-BUILD-BIT PIC S9(9) COMP-5.
       01 SHA-BUILD-I PIC S9(9) COMP-5.
       01 SHA-BUILD-J PIC S9(9) COMP-5.
       LINKAGE SECTION.
       01 L-DATA PIC X(4194304).
       01 L-LEN PIC S9(9) COMP-5.
       01 L-OUT PIC X(64).
       PROCEDURE DIVISION.
       ENTRY "SHA256-INIT".
           PERFORM P-INIT-TABLES
           MOVE 0 TO SHA-BLEN
           MOVE 0 TO SHA-TOTAL
           MOVE 1116352408 TO SHA-KV(1)
           MOVE 1899447441 TO SHA-KV(2)
           MOVE 3049323471 TO SHA-KV(3)
           MOVE 3921009573 TO SHA-KV(4)
           MOVE 961987163 TO SHA-KV(5)
           MOVE 1508970993 TO SHA-KV(6)
           MOVE 2453635748 TO SHA-KV(7)
           MOVE 2870763221 TO SHA-KV(8)
           MOVE 3624381080 TO SHA-KV(9)
           MOVE 310598401 TO SHA-KV(10)
           MOVE 607225278 TO SHA-KV(11)
           MOVE 1426881987 TO SHA-KV(12)
           MOVE 1925078388 TO SHA-KV(13)
           MOVE 2162078206 TO SHA-KV(14)
           MOVE 2614888103 TO SHA-KV(15)
           MOVE 3248222580 TO SHA-KV(16)
           MOVE 3835390401 TO SHA-KV(17)
           MOVE 4022224774 TO SHA-KV(18)
           MOVE 264347078 TO SHA-KV(19)
           MOVE 604807628 TO SHA-KV(20)
           MOVE 770255983 TO SHA-KV(21)
           MOVE 1249150122 TO SHA-KV(22)
           MOVE 1555081692 TO SHA-KV(23)
           MOVE 1996064986 TO SHA-KV(24)
           MOVE 2554220882 TO SHA-KV(25)
           MOVE 2821834349 TO SHA-KV(26)
           MOVE 2952996808 TO SHA-KV(27)
           MOVE 3210313671 TO SHA-KV(28)
           MOVE 3336571891 TO SHA-KV(29)
           MOVE 3584528711 TO SHA-KV(30)
           MOVE 113926993 TO SHA-KV(31)
           MOVE 338241895 TO SHA-KV(32)
           MOVE 666307205 TO SHA-KV(33)
           MOVE 773529912 TO SHA-KV(34)
           MOVE 1294757372 TO SHA-KV(35)
           MOVE 1396182291 TO SHA-KV(36)
           MOVE 1695183700 TO SHA-KV(37)
           MOVE 1986661051 TO SHA-KV(38)
           MOVE 2177026350 TO SHA-KV(39)
           MOVE 2456956037 TO SHA-KV(40)
           MOVE 2730485921 TO SHA-KV(41)
           MOVE 2820302411 TO SHA-KV(42)
           MOVE 3259730800 TO SHA-KV(43)
           MOVE 3345764771 TO SHA-KV(44)
           MOVE 3516065817 TO SHA-KV(45)
           MOVE 3600352804 TO SHA-KV(46)
           MOVE 4094571909 TO SHA-KV(47)
           MOVE 275423344 TO SHA-KV(48)
           MOVE 430227734 TO SHA-KV(49)
           MOVE 506948616 TO SHA-KV(50)
           MOVE 659060556 TO SHA-KV(51)
           MOVE 883997877 TO SHA-KV(52)
           MOVE 958139571 TO SHA-KV(53)
           MOVE 1322822218 TO SHA-KV(54)
           MOVE 1537002063 TO SHA-KV(55)
           MOVE 1747873779 TO SHA-KV(56)
           MOVE 1955562222 TO SHA-KV(57)
           MOVE 2024104815 TO SHA-KV(58)
           MOVE 2227730452 TO SHA-KV(59)
           MOVE 2361852424 TO SHA-KV(60)
           MOVE 2428436474 TO SHA-KV(61)
           MOVE 2756734187 TO SHA-KV(62)
           MOVE 3204031479 TO SHA-KV(63)
           MOVE 3329325298 TO SHA-KV(64)
           MOVE 1779033703 TO SHA-HV(1)
           MOVE 3144134277 TO SHA-HV(2)
           MOVE 1013904242 TO SHA-HV(3)
           MOVE 2773480762 TO SHA-HV(4)
           MOVE 1359893119 TO SHA-HV(5)
           MOVE 2600822924 TO SHA-HV(6)
           MOVE 528734635 TO SHA-HV(7)
           MOVE 1541459225 TO SHA-HV(8)
           GOBACK.

       ENTRY "SHA256-UPDATE" USING L-DATA L-LEN.
           IF SHA-READY = 0
              PERFORM P-INIT-TABLES
           END-IF
           MOVE 1 TO SHA-I
           PERFORM UNTIL SHA-I > L-LEN
              MOVE FUNCTION ORD(L-DATA(SHA-I:1)) TO SHA-BYTE
              SUBTRACT 1 FROM SHA-BYTE
              ADD 1 TO SHA-BLEN
              MOVE FUNCTION CHAR(SHA-BYTE + 1)
                TO SHA-BLOCK(SHA-BLEN:1)
              IF SHA-BLEN = 64
                 PERFORM P-COMPRESS
                 MOVE 0 TO SHA-BLEN
              END-IF
              ADD 1 TO SHA-I
           END-PERFORM
           ADD L-LEN TO SHA-TOTAL
           GOBACK.

       ENTRY "SHA256-FINAL" USING L-OUT.
           IF SHA-READY = 0
              PERFORM P-INIT-TABLES
           END-IF
           ADD 1 TO SHA-BLEN
           MOVE X"80" TO SHA-BLOCK(SHA-BLEN:1)
           IF SHA-BLEN > 56
              PERFORM UNTIL SHA-BLEN = 64
                 ADD 1 TO SHA-BLEN
                 MOVE X"00" TO SHA-BLOCK(SHA-BLEN:1)
              END-PERFORM
              PERFORM P-COMPRESS
              MOVE 0 TO SHA-BLEN
           END-IF
           PERFORM UNTIL SHA-BLEN = 56
              ADD 1 TO SHA-BLEN
              MOVE X"00" TO SHA-BLOCK(SHA-BLEN:1)
           END-PERFORM
           COMPUTE SHA-BITLEN = SHA-TOTAL * 8
           PERFORM VARYING SHA-J FROM 1 BY 1 UNTIL SHA-J > 8
              COMPUTE SHA-TMP = FUNCTION MOD(SHA-BITLEN, 256)
              COMPUTE SHA-BITLEN = SHA-BITLEN / 256
              COMPUTE SHA-IDX = SHA-BLEN + 9 - SHA-J
              MOVE FUNCTION CHAR(SHA-TMP + 1)
                TO SHA-BLOCK(SHA-IDX:1)
           END-PERFORM
           ADD 8 TO SHA-BLEN
           PERFORM P-COMPRESS
           MOVE 0 TO SHA-BLEN
           PERFORM VARYING SHA-I FROM 1 BY 1 UNTIL SHA-I > 8
              MOVE SHA-HV(SHA-I) TO SHA-HEX-VAL
              COMPUTE SHA-J = (SHA-I - 1) * 8
              PERFORM VARYING SHA-IDX FROM 1 BY 1
                 UNTIL SHA-IDX > 8
                 COMPUTE SHA-HEX-NIB = FUNCTION MOD(
                    SHA-HEX-VAL / SHA-P2(33 - SHA-IDX * 4), 16)
                 IF SHA-HEX-NIB < 10
                    MOVE FUNCTION CHAR(SHA-HEX-NIB + 49)
                      TO L-OUT(SHA-J + SHA-IDX:1)
                 ELSE
                    MOVE FUNCTION CHAR(SHA-HEX-NIB + 88)
                      TO L-OUT(SHA-J + SHA-IDX:1)
                 END-IF
              END-PERFORM
           END-PERFORM
           GOBACK.

       P-INIT-TABLES.
           IF SHA-READY = 1
              EXIT PARAGRAPH
           END-IF
           MOVE 1 TO SHA-P2(1)
           PERFORM VARYING SHA-I FROM 2 BY 1 UNTIL SHA-I > 33
              COMPUTE SHA-P2(SHA-I) = SHA-P2(SHA-I - 1) * 2
           END-PERFORM
           PERFORM VARYING SHA-I FROM 0 BY 1 UNTIL SHA-I > 15
              PERFORM VARYING SHA-J FROM 0 BY 1 UNTIL SHA-J > 15
                 MOVE 0 TO SHA-BUILD-R
                 MOVE 0 TO SHA-BUILD-BIT
                 PERFORM VARYING SHA-BUILD-I FROM 0 BY 1
                    UNTIL SHA-BUILD-I > 3
                    COMPUTE SHA-BUILD-A =
                       FUNCTION MOD(SHA-I / SHA-P2(SHA-BUILD-I + 1), 2)
                    COMPUTE SHA-BUILD-B =
                       FUNCTION MOD(SHA-J / SHA-P2(SHA-BUILD-I + 1), 2)
                    IF SHA-BUILD-A = 1 AND SHA-BUILD-B = 1
                       COMPUTE SHA-BUILD-R =
                          SHA-BUILD-R + SHA-P2(SHA-BUILD-I + 1)
                    END-IF
                 END-PERFORM
                 COMPUTE SHA-TMP = SHA-I * 16 + SHA-J + 1
                 MOVE SHA-BUILD-R TO SHA-AND-V(SHA-TMP)
              END-PERFORM
           END-PERFORM
           MOVE 1 TO SHA-READY
           EXIT.

       P-COMPRESS.
           PERFORM VARYING SHA-CI FROM 1 BY 1 UNTIL SHA-CI > 16
              MOVE 0 TO SHA-WV(SHA-CI)
              COMPUTE SHA-IDX = (SHA-CI - 1) * 4
              PERFORM VARYING SHA-CJ FROM 1 BY 1 UNTIL SHA-CJ > 4
                 MOVE FUNCTION ORD(SHA-BLOCK(SHA-IDX + SHA-CJ:1))
                   TO SHA-BYTE
                 SUBTRACT 1 FROM SHA-BYTE
                 COMPUTE SHA-WV(SHA-CI) =
                    SHA-WV(SHA-CI) * 256 + SHA-BYTE
              END-PERFORM
           END-PERFORM
           PERFORM VARYING SHA-CI FROM 17 BY 1 UNTIL SHA-CI > 64
              MOVE SHA-WV(SHA-CI - 2) TO SHA-IN
              PERFORM P-SMALL-SIGMA1
              MOVE SHA-OUT TO SHA-T1
              MOVE SHA-WV(SHA-CI - 15) TO SHA-IN
              PERFORM P-SMALL-SIGMA0
              MOVE SHA-OUT TO SHA-T2
              MOVE SHA-T1 TO SHA-OP-A
              MOVE SHA-WV(SHA-CI - 7) TO SHA-OP-B
              PERFORM P-ADD32
              MOVE SHA-OP-R TO SHA-T1
              MOVE SHA-T1 TO SHA-OP-A
              MOVE SHA-T2 TO SHA-OP-B
              PERFORM P-ADD32
              MOVE SHA-OP-R TO SHA-T1
              MOVE SHA-T1 TO SHA-OP-A
              MOVE SHA-WV(SHA-CI - 16) TO SHA-OP-B
              PERFORM P-ADD32
              MOVE SHA-OP-R TO SHA-WV(SHA-CI)
           END-PERFORM
           PERFORM VARYING SHA-CI FROM 1 BY 1 UNTIL SHA-CI > 8
              MOVE SHA-HV(SHA-CI) TO SHA-VV(SHA-CI)
           END-PERFORM
           PERFORM VARYING SHA-CI FROM 1 BY 1 UNTIL SHA-CI > 64
              MOVE SHA-VV(5) TO SHA-IN
              PERFORM P-BIG-SIGMA1
              MOVE SHA-OUT TO SHA-T1
              MOVE SHA-VV(5) TO SHA-X
              MOVE SHA-VV(6) TO SHA-Y
              MOVE SHA-VV(7) TO SHA-Z
              PERFORM P-CH
              MOVE SHA-T1 TO SHA-OP-A
              MOVE SHA-OUT TO SHA-OP-B
              PERFORM P-ADD32
              MOVE SHA-OP-R TO SHA-T1
              MOVE SHA-T1 TO SHA-OP-A
              MOVE SHA-VV(8) TO SHA-OP-B
              PERFORM P-ADD32
              MOVE SHA-OP-R TO SHA-T1
              MOVE SHA-T1 TO SHA-OP-A
              MOVE SHA-KV(SHA-CI) TO SHA-OP-B
              PERFORM P-ADD32
              MOVE SHA-OP-R TO SHA-T1
              MOVE SHA-T1 TO SHA-OP-A
              MOVE SHA-WV(SHA-CI) TO SHA-OP-B
              PERFORM P-ADD32
              MOVE SHA-OP-R TO SHA-T1
              MOVE SHA-VV(1) TO SHA-IN
              PERFORM P-BIG-SIGMA0
              MOVE SHA-OUT TO SHA-T2
              MOVE SHA-VV(1) TO SHA-X
              MOVE SHA-VV(2) TO SHA-Y
              MOVE SHA-VV(3) TO SHA-Z
              PERFORM P-MAJ
              MOVE SHA-T2 TO SHA-OP-A
              MOVE SHA-OUT TO SHA-OP-B
              PERFORM P-ADD32
              MOVE SHA-OP-R TO SHA-T2
              MOVE SHA-VV(7) TO SHA-VV(8)
              MOVE SHA-VV(6) TO SHA-VV(7)
              MOVE SHA-VV(5) TO SHA-VV(6)
              MOVE SHA-VV(4) TO SHA-OP-A
              MOVE SHA-T1 TO SHA-OP-B
              PERFORM P-ADD32
              MOVE SHA-OP-R TO SHA-VV(5)
              MOVE SHA-VV(3) TO SHA-VV(4)
              MOVE SHA-VV(2) TO SHA-VV(3)
              MOVE SHA-VV(1) TO SHA-VV(2)
              MOVE SHA-T1 TO SHA-OP-A
              MOVE SHA-T2 TO SHA-OP-B
              PERFORM P-ADD32
              MOVE SHA-OP-R TO SHA-VV(1)
           END-PERFORM
           PERFORM VARYING SHA-CI FROM 1 BY 1 UNTIL SHA-CI > 8
              MOVE SHA-HV(SHA-CI) TO SHA-OP-A
              MOVE SHA-VV(SHA-CI) TO SHA-OP-B
              PERFORM P-ADD32
              MOVE SHA-OP-R TO SHA-HV(SHA-CI)
           END-PERFORM
           EXIT.

       P-AND32.
           MOVE 0 TO SHA-OP-R
           MOVE SHA-OP-A TO SHA-TA
           MOVE SHA-OP-B TO SHA-TB
           MOVE 1 TO SHA-MULT
           PERFORM 8 TIMES
              COMPUTE SHA-NA = FUNCTION MOD(SHA-TA, 16)
              DIVIDE SHA-TA BY 16 GIVING SHA-TA
              COMPUTE SHA-NB = FUNCTION MOD(SHA-TB, 16)
              DIVIDE SHA-TB BY 16 GIVING SHA-TB
              COMPUTE SHA-NR = SHA-AND-V(SHA-NA * 16 + SHA-NB + 1)
              COMPUTE SHA-OP-R = SHA-OP-R + SHA-NR * SHA-MULT
              COMPUTE SHA-MULT = SHA-MULT * 16
           END-PERFORM
           EXIT.

       P-XOR32.
           MOVE SHA-OP-A TO SHA-XA
           MOVE SHA-OP-B TO SHA-XB
           PERFORM P-AND32
           COMPUTE SHA-OP-R = SHA-XA + SHA-XB - 2 * SHA-OP-R
           EXIT.

       P-NOT32.
           COMPUTE SHA-OP-R = 4294967295 - SHA-OP-A
           EXIT.

       P-ADD32.
           COMPUTE SHA-OP-R =
              FUNCTION MOD(SHA-OP-A + SHA-OP-B, SHA-MOD32)
           EXIT.

       P-ROTR32.
           COMPUTE SHA-OP-R =
              SHA-OP-A / SHA-P2(SHA-OP-N + 1)
              + FUNCTION MOD(SHA-OP-A, SHA-P2(SHA-OP-N + 1))
                * SHA-P2(33 - SHA-OP-N)
           EXIT.

       P-SHR32.
           COMPUTE SHA-OP-R = SHA-OP-A / SHA-P2(SHA-OP-N + 1)
           EXIT.

       P-CH.
           MOVE SHA-X TO SHA-OP-A
           MOVE SHA-Y TO SHA-OP-B
           PERFORM P-AND32
           MOVE SHA-OP-R TO SHA-R1
           MOVE SHA-X TO SHA-OP-A
           PERFORM P-NOT32
           MOVE SHA-OP-R TO SHA-OP-A
           MOVE SHA-Z TO SHA-OP-B
           PERFORM P-AND32
           MOVE SHA-R1 TO SHA-OP-A
           MOVE SHA-OP-R TO SHA-OP-B
           PERFORM P-XOR32
           MOVE SHA-OP-R TO SHA-OUT
           EXIT.

       P-MAJ.
           MOVE SHA-X TO SHA-OP-A
           MOVE SHA-Y TO SHA-OP-B
           PERFORM P-AND32
           MOVE SHA-OP-R TO SHA-R1
           MOVE SHA-X TO SHA-OP-A
           MOVE SHA-Z TO SHA-OP-B
           PERFORM P-AND32
           MOVE SHA-OP-R TO SHA-R2
           MOVE SHA-Y TO SHA-OP-A
           MOVE SHA-Z TO SHA-OP-B
           PERFORM P-AND32
           MOVE SHA-OP-R TO SHA-R3
           MOVE SHA-R1 TO SHA-OP-A
           MOVE SHA-R2 TO SHA-OP-B
           PERFORM P-XOR32
           MOVE SHA-OP-R TO SHA-OP-A
           MOVE SHA-R3 TO SHA-OP-B
           PERFORM P-XOR32
           MOVE SHA-OP-R TO SHA-OUT
           EXIT.

       P-BIG-SIGMA0.
           MOVE SHA-IN TO SHA-OP-A
           MOVE 2 TO SHA-OP-N
           PERFORM P-ROTR32
           MOVE SHA-OP-R TO SHA-R1
           MOVE SHA-IN TO SHA-OP-A
           MOVE 13 TO SHA-OP-N
           PERFORM P-ROTR32
           MOVE SHA-OP-R TO SHA-R2
           MOVE SHA-IN TO SHA-OP-A
           MOVE 22 TO SHA-OP-N
           PERFORM P-ROTR32
           MOVE SHA-OP-R TO SHA-R3
           MOVE SHA-R1 TO SHA-OP-A
           MOVE SHA-R2 TO SHA-OP-B
           PERFORM P-XOR32
           MOVE SHA-OP-R TO SHA-R1
           MOVE SHA-R1 TO SHA-OP-A
           MOVE SHA-R3 TO SHA-OP-B
           PERFORM P-XOR32
           MOVE SHA-OP-R TO SHA-OUT
           EXIT.

       P-BIG-SIGMA1.
           MOVE SHA-IN TO SHA-OP-A
           MOVE 6 TO SHA-OP-N
           PERFORM P-ROTR32
           MOVE SHA-OP-R TO SHA-R1
           MOVE SHA-IN TO SHA-OP-A
           MOVE 11 TO SHA-OP-N
           PERFORM P-ROTR32
           MOVE SHA-OP-R TO SHA-R2
           MOVE SHA-IN TO SHA-OP-A
           MOVE 25 TO SHA-OP-N
           PERFORM P-ROTR32
           MOVE SHA-OP-R TO SHA-R3
           MOVE SHA-R1 TO SHA-OP-A
           MOVE SHA-R2 TO SHA-OP-B
           PERFORM P-XOR32
           MOVE SHA-OP-R TO SHA-R1
           MOVE SHA-R1 TO SHA-OP-A
           MOVE SHA-R3 TO SHA-OP-B
           PERFORM P-XOR32
           MOVE SHA-OP-R TO SHA-OUT
           EXIT.

       P-SMALL-SIGMA0.
           MOVE SHA-IN TO SHA-OP-A
           MOVE 7 TO SHA-OP-N
           PERFORM P-ROTR32
           MOVE SHA-OP-R TO SHA-R1
           MOVE SHA-IN TO SHA-OP-A
           MOVE 18 TO SHA-OP-N
           PERFORM P-ROTR32
           MOVE SHA-OP-R TO SHA-R2
           MOVE SHA-IN TO SHA-OP-A
           MOVE 3 TO SHA-OP-N
           PERFORM P-SHR32
           MOVE SHA-OP-R TO SHA-R3
           MOVE SHA-R1 TO SHA-OP-A
           MOVE SHA-R2 TO SHA-OP-B
           PERFORM P-XOR32
           MOVE SHA-OP-R TO SHA-R1
           MOVE SHA-R1 TO SHA-OP-A
           MOVE SHA-R3 TO SHA-OP-B
           PERFORM P-XOR32
           MOVE SHA-OP-R TO SHA-OUT
           EXIT.

       P-SMALL-SIGMA1.
           MOVE SHA-IN TO SHA-OP-A
           MOVE 17 TO SHA-OP-N
           PERFORM P-ROTR32
           MOVE SHA-OP-R TO SHA-R1
           MOVE SHA-IN TO SHA-OP-A
           MOVE 19 TO SHA-OP-N
           PERFORM P-ROTR32
           MOVE SHA-OP-R TO SHA-R2
           MOVE SHA-IN TO SHA-OP-A
           MOVE 10 TO SHA-OP-N
           PERFORM P-SHR32
           MOVE SHA-OP-R TO SHA-R3
           MOVE SHA-R1 TO SHA-OP-A
           MOVE SHA-R2 TO SHA-OP-B
           PERFORM P-XOR32
           MOVE SHA-OP-R TO SHA-R1
           MOVE SHA-R1 TO SHA-OP-A
           MOVE SHA-R3 TO SHA-OP-B
           PERFORM P-XOR32
           MOVE SHA-OP-R TO SHA-OUT
           EXIT.

       END PROGRAM SHA256.
