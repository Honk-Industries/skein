# Experimental ATS2 + Mercury build.
# Run from experiments/ats-mercury. Nothing here modifies the Rust build or installed Skein.

PATSCC ?= patscc
PATSOPT ?= patsopt
MMC ?= mmc
ATS_MEMALLOC ?= -DATS_MEMALLOC_LIBC
PATS_LIB := /opt/homebrew/Cellar/ats2-postiats/0.4.2_1/lib/ats2-postiats-0.4.2/ccomp/atslib/lib
ATS_LDFLAGS ?= -L$(PATS_LIB) -latslib
ATS_CPPFLAGS := -IATS ats/src

BUILD := build
ATS_SRC := ats/src
ATS_TESTS := ats/tests
MERCURY := mercury

.PHONY: all ats mercury tests clean

all: ats mercury

ats: $(BUILD)/skein-ats

$(BUILD):
	mkdir -p $(BUILD)

$(BUILD)/text_test: $(ATS_SRC)/text.sats $(ATS_SRC)/text.dats $(ATS_TESTS)/text_test.dats | $(BUILD)
	$(PATSCC) $(ATS_MEMALLOC) $(ATS_CPPFLAGS) -o $@ $(ATS_SRC)/text.dats $(ATS_TESTS)/text_test.dats $(ATS_LDFLAGS)

$(BUILD)/json_test: $(ATS_SRC)/json.sats $(ATS_SRC)/json.dats $(ATS_TESTS)/json_test.dats | $(BUILD)
	$(PATSCC) $(ATS_MEMALLOC) $(ATS_CPPFLAGS) -o $@ $(ATS_SRC)/json.dats $(ATS_TESTS)/json_test.dats $(ATS_LDFLAGS)

$(BUILD)/storage_test: $(ATS_SRC)/sha256.sats $(ATS_SRC)/sha256.dats $(ATS_SRC)/frame.sats $(ATS_SRC)/frame.dats $(ATS_SRC)/journal.sats $(ATS_SRC)/journal.dats $(ATS_SRC)/json.sats $(ATS_SRC)/json.dats $(ATS_TESTS)/storage_test.dats | $(BUILD)
	$(PATSCC) $(ATS_MEMALLOC) $(ATS_CPPFLAGS) -o $@ $(ATS_SRC)/sha256.dats $(ATS_SRC)/frame.dats $(ATS_SRC)/journal.dats $(ATS_SRC)/json.dats $(ATS_TESTS)/storage_test.dats $(ATS_LDFLAGS)

$(BUILD)/proc_test: $(ATS_SRC)/proc.sats $(ATS_SRC)/proc.dats $(ATS_TESTS)/proc_test.dats | $(BUILD)
	$(PATSCC) $(ATS_MEMALLOC) $(ATS_CPPFLAGS) -o $@ $(ATS_SRC)/proc.dats $(ATS_TESTS)/proc_test.dats $(ATS_LDFLAGS)

$(BUILD)/skein-ats: $(ATS_SRC)/main.dats $(ATS_SRC)/sha256.dats $(ATS_SRC)/frame.dats $(ATS_SRC)/journal.dats $(ATS_SRC)/json.dats $(ATS_SRC)/text.dats $(ATS_SRC)/proc.dats | $(BUILD)
	$(PATSCC) $(ATS_MEMALLOC) $(ATS_CPPFLAGS) -o $@ $(ATS_SRC)/sha256.dats $(ATS_SRC)/frame.dats $(ATS_SRC)/journal.dats $(ATS_SRC)/json.dats $(ATS_SRC)/text.dats $(ATS_SRC)/proc.dats $(ATS_SRC)/main.dats $(ATS_LDFLAGS)

mercury: $(MERCURY)/skein_mercury

$(MERCURY)/skein_mercury: $(wildcard $(MERCURY)/*.m) $(wildcard $(MERCURY)/tests/*.m)
	cd $(MERCURY) && $(MMC) --make skein_mercury

tests: $(BUILD)/text_test $(BUILD)/json_test $(BUILD)/storage_test $(BUILD)/proc_test
	$(BUILD)/text_test
	$(BUILD)/json_test
	$(BUILD)/storage_test
	$(BUILD)/proc_test
	sh tests/differential.sh

clean:
	rm -rf $(BUILD) $(MERCURY)/Mercury $(MERCURY)/skein_mercury $(MERCURY)/*.c $(MERCURY)/*.o $(MERCURY)/*.h
