IMAGE := talus-ci:local

.PHONY: ci

ci:
	docker build --tag $(IMAGE) --file Dockerfile .
	docker run --rm $(IMAGE)
